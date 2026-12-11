//! chgrp — change file group.
#![forbid(unsafe_code)]

use rustix::fs::{chown, Gid, Uid};
use std::io;
use std::path::Path;

/// Parse a group spec into a gid option.
pub fn parse_group(spec: &str) -> Option<u32> {
    let g = spec.strip_prefix(':').unwrap_or(spec);
    if g.is_empty() {
        return None;
    }
    resolve_group(g)
}

fn resolve_group(name: &str) -> Option<u32> {
    if let Ok(n) = name.parse::<u32>() {
        return Some(n);
    }
    if let Ok(data) = std::fs::read_to_string("/etc/group") {
        for line in data.lines() {
            let f: Vec<&str> = line.split(':').collect();
            if f.len() >= 3 && f[0] == name {
                return f[2].parse().ok();
            }
        }
    }
    None
}

/// Change owner/group of path.
pub fn change_owner(path: &str, uid: Option<u32>, gid: Option<u32>) -> io::Result<()> {
    chown(
        Path::new(path),
        uid.map(Uid::from_raw),
        gid.map(Gid::from_raw),
    )
    .map_err(|e| io::Error::other(e.to_string()))
}
