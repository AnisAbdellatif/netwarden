use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Query {
    pub id: u16,
    pub name: String,
    pub qtype: u16,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn name(bytes: &[u8], cursor: &mut usize) -> Option<String> {
    let mut at = *cursor;
    let mut end = None;
    let mut name = String::new();
    // Bound the walk even for malicious chains made entirely of pointers.
    for _ in 0..255 {
        let len = *bytes.get(at)?;
        if len & 0xc0 == 0xc0 {
            let target = usize::from(u16_at(bytes, at)? & 0x3fff);
            if !(12..at).contains(&target) {
                return None;
            }
            end.get_or_insert(at + 2);
            at = target;
        } else if len == 0 {
            *cursor = end.unwrap_or(at + 1);
            return Some(name);
        } else {
            let len = usize::from(len);
            if len > 63 || name.len() + len + usize::from(!name.is_empty()) > 253 {
                return None;
            }
            let label = bytes.get(at + 1..at + 1 + len)?;
            if !label.iter().all(|b| b.is_ascii_graphic() && *b != b'.') {
                return None;
            }
            if !name.is_empty() {
                name.push('.');
            }
            name.extend(label.iter().map(|b| b.to_ascii_lowercase() as char));
            at += 1 + len;
        }
    }
    None
}

fn question(bytes: &[u8]) -> Option<(Query, u16, usize)> {
    if u16_at(bytes, 4)? != 1 || bytes.len() < 12 {
        return None;
    }
    let mut at = 12;
    let name = name(bytes, &mut at)?;
    Some((
        Query {
            id: u16_at(bytes, 0)?,
            name,
            qtype: u16_at(bytes, at)?,
        },
        u16_at(bytes, at + 2)?,
        at + 4,
    ))
}

pub(super) fn parse_query(bytes: &[u8]) -> Option<Query> {
    if bytes.get(2)? & 0xf8 != 0 {
        return None;
    }
    question(bytes).map(|(query, _, _)| query)
}

#[cfg(target_os = "android")]
pub(super) fn matches_reply(query: &[u8], reply: &[u8]) -> bool {
    reply.get(2).is_some_and(|flags| flags & 0x80 != 0)
        && query.get(..2).is_some_and(|id| reply.get(..2) == Some(id))
        && match (question(query), question(reply)) {
            (Some((q, class, _)), Some((r, reply_class, _))) => q == r && class == reply_class,
            // Some upstream error responses omit the question entirely.
            (Some(_), None) => reply.get(3).is_some_and(|flags| flags & 0x0f != 0),
            (None, _) => true,
        }
}

pub(super) fn parse_answers(bytes: &[u8]) -> Vec<(String, IpAddr, u32)> {
    answers(bytes).unwrap_or_default()
}

fn answers(bytes: &[u8]) -> Option<Vec<(String, IpAddr, u32)>> {
    if bytes.get(2)? & 0xfa != 0x80 || bytes.get(3)? & 0x0f != 0 {
        return None;
    }
    let (query, class, mut at) = question(bytes)?;
    if class != 1 {
        return None;
    }
    let mut aliases = HashMap::new();
    let mut addresses = HashMap::<_, Vec<_>>::new();
    for _ in 0..u16_at(bytes, 6)? {
        let owner = name(bytes, &mut at)?;
        let kind = u16_at(bytes, at)?;
        let class = u16_at(bytes, at + 2)?;
        let ttl = u32::from_be_bytes(bytes.get(at + 4..at + 8)?.try_into().ok()?);
        let len = usize::from(u16_at(bytes, at + 8)?);
        at += 10;
        let data = bytes.get(at..at + len)?;
        if class == 1 {
            match (kind, len) {
                (1, 4) => addresses
                    .entry(owner)
                    .or_default()
                    .push((Ipv4Addr::from(<[u8; 4]>::try_from(data).ok()?).into(), ttl)),
                (28, 16) => addresses
                    .entry(owner)
                    .or_default()
                    .push((Ipv6Addr::from(<[u8; 16]>::try_from(data).ok()?).into(), ttl)),
                (5, _) => {
                    let mut pos = at;
                    let target = name(bytes, &mut pos)?;
                    if pos != at + len {
                        return None;
                    }
                    aliases.insert(owner, (target, ttl));
                }
                _ => {}
            }
        }
        at += len;
    }
    let mut owner = &query.name;
    let mut ttl = u32::MAX;
    for _ in 0..=aliases.len() {
        if let Some((target, alias_ttl)) = aliases.get(owner) {
            owner = target;
            ttl = ttl.min(*alias_ttl);
        } else {
            return Some(
                addresses
                    .remove(owner)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(ip, answer_ttl)| (query.name.clone(), ip, ttl.min(answer_ttl)))
                    .collect(),
            );
        }
    }
    None
}

fn reply_with_flags(bytes: &[u8], flags: u8) -> Option<(Vec<u8>, u16)> {
    let (_, class, end) = question(bytes)?;
    let mut reply = bytes[..end].to_vec();
    reply[2] = 0x80 | (bytes[2] & 1) | flags;
    reply[3] = 0x80;
    reply[6..12].fill(0);
    Some((reply, class))
}

pub(super) fn blocked_reply(bytes: &[u8]) -> Vec<u8> {
    let Some(query) = parse_query(bytes) else {
        return Vec::new();
    };
    let Some((mut reply, class)) = reply_with_flags(bytes, 0) else {
        return Vec::new();
    };
    let len = match (class, query.qtype) {
        (1, 1) => 4,
        (1, 28) => 16,
        _ => return reply,
    };
    reply[7] = 1;
    reply.extend([0xc0, 0x0c]);
    reply.extend(query.qtype.to_be_bytes());
    // TTL 1 s: a long TTL keeps 0.0.0.0 cached after the rule is removed (connection refused).
    reply.extend([0, 1, 0, 0, 0, 1, 0, len]);
    reply.resize(reply.len() + usize::from(len), 0);
    reply
}

// ipstack clips UDP at the tun MTU; send TC instead so the client retries over TCP.
#[cfg(target_os = "android")]
pub(super) fn truncated_reply(query: &[u8]) -> Option<Vec<u8>> {
    reply_with_flags(query, 2).map(|(reply, _)| reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &[u8] = include_bytes!("fixtures/wikipedia-a.bin");

    #[test]
    fn captured_compressed_cname_reply() {
        assert_eq!(
            parse_answers(ANSWER),
            vec![(
                "www.wikipedia.org".into(),
                "185.15.59.224".parse().unwrap(),
                6
            )]
        );
        for end in 0..ANSWER.len() {
            assert!(parse_answers(&ANSWER[..end]).is_empty());
        }
        let mut cycle = ANSWER.to_vec();
        cycle[64..66].copy_from_slice(&[0xc0, 64]);
        assert!(parse_answers(&cycle).is_empty());
    }

    #[test]
    fn query_and_blocked_replies() {
        let mut query = ANSWER[..35].to_vec();
        query[2..4].copy_from_slice(&[1, 0]);
        query[7] = 0;
        for (qtype, ip) in [(1, Some("0.0.0.0")), (28, Some("::")), (65, None)] {
            query[32] = qtype;
            assert_eq!(
                parse_query(&query),
                Some(Query {
                    id: 0xf329,
                    name: "www.wikipedia.org".into(),
                    qtype: qtype.into()
                })
            );
            let reply = blocked_reply(&query);
            assert_eq!(&reply[..4], &[0xf3, 0x29, 0x81, 0x80]);
            assert_eq!(
                parse_answers(&reply),
                ip.into_iter()
                    .map(|ip| ("www.wikipedia.org".into(), ip.parse().unwrap(), 1))
                    .collect::<Vec<_>>()
            );
        }
        for end in 0..query.len() {
            assert!(parse_query(&query[..end]).is_none());
            assert!(blocked_reply(&query[..end]).is_empty());
        }
    }
}
