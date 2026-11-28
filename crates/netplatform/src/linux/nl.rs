//! Minimal netlink: a socket, message framing and attribute parsing.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::Duration;

pub struct Socket(OwnedFd);

impl Socket {
    pub fn open(protocol: i32) -> io::Result<Socket> {
        let fd = unsafe { libc::socket(libc::AF_NETLINK, libc::SOCK_RAW | libc::SOCK_CLOEXEC, protocol) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Socket(unsafe { OwnedFd::from_raw_fd(fd) }))
    }

    pub fn send(&self, msg: &[u8]) -> io::Result<()> {
        let mut addr: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
        addr.nl_family = libc::AF_NETLINK as u16;
        let n = unsafe {
            libc::sendto(
                self.0.as_raw_fd(),
                msg.as_ptr().cast(),
                msg.len(),
                0,
                (&addr as *const libc::sockaddr_nl).cast(),
                std::mem::size_of_val(&addr) as u32,
            )
        };
        if n < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    pub fn recv<'a>(&self, buf: &'a mut [u8]) -> io::Result<&'a [u8]> {
        let n = unsafe { libc::recv(self.0.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len(), 0) };
        if n < 0 { Err(io::Error::last_os_error()) } else { Ok(&buf[..n as usize]) }
    }

    pub fn set_opt(&self, level: i32, name: i32, value: i32) {
        unsafe {
            libc::setsockopt(self.0.as_raw_fd(), level, name, (&value as *const i32).cast(), 4);
        }
    }

    pub fn set_timeout(&self, d: Duration) {
        let tv = libc::timeval { tv_sec: d.as_secs() as _, tv_usec: d.subsec_micros() as _ };
        unsafe {
            libc::setsockopt(
                self.0.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_RCVTIMEO,
                (&tv as *const libc::timeval).cast(),
                std::mem::size_of_val(&tv) as u32,
            );
        }
    }

    /// Sends a request and calls `f` with each reply payload until the kernel says done or
    /// acknowledges.
    pub fn request(&self, msg: &[u8], mut f: impl FnMut(&[u8])) -> io::Result<()> {
        self.send(msg)?;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            for (ty, payload) in messages(self.recv(&mut buf)?) {
                match ty as i32 {
                    libc::NLMSG_DONE => return Ok(()),
                    libc::NLMSG_ERROR => {
                        let code = i32::from_ne_bytes(payload.get(..4).ok_or(io::ErrorKind::InvalidData)?.try_into().unwrap());
                        return if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(-code)) };
                    }
                    _ => f(payload),
                }
            }
        }
    }
}

pub fn align(n: usize) -> usize {
    (n + 3) & !3
}

/// A request message: header (sequence and port 0, the kernel fills the port) + payload.
pub fn message(ty: u16, flags: u16, payload: &[u8]) -> Vec<u8> {
    let len = 16 + payload.len();
    let mut m = Vec::with_capacity(align(len));
    m.extend((len as u32).to_ne_bytes());
    m.extend(ty.to_ne_bytes());
    m.extend((flags | libc::NLM_F_REQUEST as u16).to_ne_bytes());
    m.extend([0u8; 8]);
    m.extend(payload);
    m.resize(align(len), 0);
    m
}

/// One attribute, padded.
pub fn attr(ty: u16, payload: &[u8]) -> Vec<u8> {
    let len = 4 + payload.len();
    let mut a = Vec::with_capacity(align(len));
    a.extend((len as u16).to_ne_bytes());
    a.extend(ty.to_ne_bytes());
    a.extend(payload);
    a.resize(align(len), 0);
    a
}

/// (type, payload) of each message in a received buffer.
pub fn messages(buf: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    tlv(buf, 16, |b| u32::from_ne_bytes(b[0..4].try_into().unwrap()) as usize, |b| u16::from_ne_bytes([b[4], b[5]]))
}

/// (type without the nested/byte-order flags, payload) of each attribute.
pub fn attrs(buf: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    tlv(buf, 4, |b| u16::from_ne_bytes([b[0], b[1]]) as usize, |b| u16::from_ne_bytes([b[2], b[3]]) & 0x3fff)
}

fn tlv(
    mut buf: &[u8],
    hdr: usize,
    len_of: fn(&[u8]) -> usize,
    ty_of: fn(&[u8]) -> u16,
) -> impl Iterator<Item = (u16, &[u8])> {
    std::iter::from_fn(move || {
        if buf.len() < hdr {
            return None;
        }
        let len = len_of(buf);
        if len < hdr || len > buf.len() {
            return None;
        }
        let item = (ty_of(buf), &buf[hdr..len]);
        buf = &buf[align(len).min(buf.len())..];
        Some(item)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut payload = attr(1, &[7, 8, 9]);
        payload.extend(attr(0x8000 | 2, &attr(8, &5u32.to_be_bytes())));
        let m = message(20, 0, &payload);
        let (ty, p) = messages(&m).next().unwrap();
        assert_eq!(ty, 20);
        let a: Vec<_> = attrs(p).collect();
        assert_eq!(a[0], (1, &[7u8, 8, 9][..]));
        assert_eq!(a[1].0, 2);
        assert_eq!(attrs(a[1].1).next(), Some((8, &5u32.to_be_bytes()[..])));
    }
}
