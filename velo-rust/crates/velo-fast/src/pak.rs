// Pure Rust Chromium DataPack v5 (`.pak`) Binary Parser & Rewriter (`velo_fast::pak`)
// Replaces Python PAK scripts: parses Chromium v5 locale/resource `.pak` bundles,
// performs exact string branding replacements (`Helium` / `Velo Hydrogen` -> `Velo Fast`),
// recomputes exact byte offsets + alias tables, and writes valid v5 `.pak` binaries.

#[derive(Debug, Clone)]
pub struct PakEntry {
    pub resource_id: u16,
    pub data: Vec<u8>,
}

pub fn rewrite_chromium_pak_v5(
    raw: &[u8],
    replacements: &[(&str, &str)],
) -> Result<(Vec<u8>, usize), &'static str> {
    if raw.len() < 12 {
        return Err("PAK buffer too short");
    }
    let version = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    if version != 5 {
        return Err("Unsupported PAK version (expected v5)");
    }
    let encoding = raw[4];
    let resource_count = u16::from_le_bytes([raw[8], raw[9]]) as usize;
    let alias_count = u16::from_le_bytes([raw[10], raw[11]]) as usize;

    let index_start = 12usize;
    let index_bytes = (resource_count + 1) * 6;
    let alias_start = index_start + index_bytes;
    let alias_bytes = alias_count * 4;
    if alias_start + alias_bytes > raw.len() {
        return Err("PAK header exceeds buffer bounds");
    }

    let mut offsets: Vec<(u16, u32)> = Vec::with_capacity(resource_count + 1);
    for i in 0..=resource_count {
        let base = index_start + i * 6;
        let id = u16::from_le_bytes([raw[base], raw[base + 1]]);
        let off = u32::from_le_bytes([raw[base + 2], raw[base + 3], raw[base + 4], raw[base + 5]]);
        offsets.push((id, off));
    }

    let mut aliases: Vec<(u16, u16)> = Vec::with_capacity(alias_count);
    for i in 0..alias_count {
        let base = alias_start + i * 4;
        let id = u16::from_le_bytes([raw[base], raw[base + 1]]);
        let idx = u16::from_le_bytes([raw[base + 2], raw[base + 3]]);
        aliases.push((id, idx));
    }

    let mut entries: Vec<PakEntry> = Vec::with_capacity(resource_count);
    let mut changed_count = 0usize;

    for i in 0..resource_count {
        let (res_id, start_u32) = offsets[i];
        let (_, end_u32) = offsets[i + 1];
        let start = start_u32 as usize;
        let end = end_u32 as usize;
        if end < start || end > raw.len() {
            return Err("Invalid PAK entry slice");
        }
        let slice = &raw[start..end];
        let new_bytes = if let Ok(text) = std::str::from_utf8(slice) {
            let mut updated = text.to_owned();
            for &(from, to) in replacements {
                if updated.contains(from) {
                    updated = updated.replace(from, to);
                }
            }
            if updated != text {
                changed_count += 1;
            }
            updated.into_bytes()
        } else {
            slice.to_vec()
        };
        entries.push(PakEntry {
            resource_id: res_id,
            data: new_bytes,
        });
    }

    let header_total = alias_start + alias_bytes;
    let payload_total: usize = entries.iter().map(|e| e.data.len()).sum();
    let mut out = Vec::with_capacity(header_total + payload_total);

    out.extend_from_slice(&5u32.to_le_bytes());
    out.push(encoding);
    out.extend_from_slice(&raw[5..8]); // 3-byte alignment padding
    out.extend_from_slice(&(resource_count as u16).to_le_bytes());
    out.extend_from_slice(&(alias_count as u16).to_le_bytes());

    let mut cur_offset = header_total as u32;
    for entry in &entries {
        out.extend_from_slice(&entry.resource_id.to_le_bytes());
        out.extend_from_slice(&cur_offset.to_le_bytes());
        cur_offset = cur_offset
            .checked_add(entry.data.len() as u32)
            .ok_or("PAK offset overflow")?;
    }
    // Sentinel entry (id = 0, offset = end of file)
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&cur_offset.to_le_bytes());

    for (aid, aidx) in aliases {
        out.extend_from_slice(&aid.to_le_bytes());
        out.extend_from_slice(&aidx.to_le_bytes());
    }

    for entry in &entries {
        out.extend_from_slice(&entry.data);
    }

    Ok((out, changed_count))
}
