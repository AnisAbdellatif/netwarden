fn take<'a>(input: &mut &'a [u8], len: usize) -> Option<&'a [u8]> {
    let (value, rest) = input.split_at_checked(len)?;
    *input = rest;
    Some(value)
}

fn integer(input: &mut &[u8], len: usize) -> Option<usize> {
    Some(
        take(input, len)?
            .iter()
            .fold(0, |n, &b| (n << 8) | usize::from(b)),
    )
}

fn vector<'a>(input: &mut &'a [u8], width: usize) -> Option<&'a [u8]> {
    let len = integer(input, width)?;
    take(input, len)
}

pub(super) fn record_end(bytes: &[u8]) -> Option<usize> {
    if bytes.first() != Some(&22) || bytes.get(1) != Some(&3) {
        return None;
    }
    let size = u16::from_be_bytes(bytes.get(3..5)?.try_into().ok()?);
    Some(5 + usize::from(size))
}

pub(super) fn parse_sni(bytes: &[u8]) -> Option<String> {
    let mut record = bytes.get(5..record_end(bytes)?)?;
    if integer(&mut record, 1)? != 1 {
        return None;
    }
    let mut hello = vector(&mut record, 3)?;
    take(&mut hello, 34)?; // Version and random.
    vector(&mut hello, 1)?; // Session ID.
    vector(&mut hello, 2)?; // Cipher suites.
    vector(&mut hello, 1)?; // Compression methods.
    let mut extensions = vector(&mut hello, 2)?;
    while !extensions.is_empty() {
        let kind = integer(&mut extensions, 2)?;
        let mut extension = vector(&mut extensions, 2)?;
        if kind == 0 {
            let mut names = vector(&mut extension, 2)?;
            if !extension.is_empty() || integer(&mut names, 1)? != 0 {
                return None;
            }
            let host = vector(&mut names, 2)?;
            if host.is_empty()
                || host.len() > 253
                || !names.is_empty()
                || !host
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
            {
                return None;
            }
            return Some(
                std::str::from_utf8(host)
                    .ok()?
                    .trim_end_matches('.')
                    .to_ascii_lowercase(),
            );
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_client_hello() {
        let hello = include_bytes!("fixtures/client-hello.bin");
        assert_eq!(parse_sni(hello).as_deref(), Some("www.wikipedia.org"));
        for end in 0..hello.len() {
            assert!(parse_sni(&hello[..end]).is_none());
        }
        let mut fragment = hello[..100].to_vec();
        fragment[3..5].copy_from_slice(&95u16.to_be_bytes());
        assert!(parse_sni(&fragment).is_none());
        assert!(parse_sni(b"GET / HTTP/1.1\r\n\r\n").is_none());
    }
}
