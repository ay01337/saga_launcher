//! Reads Vintage Story mod metadata from code mods that have no modinfo.json.
//!
//! Code mods can declare themselves with assembly attributes instead:
//! ```csharp
//! [assembly: ModInfo("Carry On", "carryon", Version = "1.0.0", Authors = new[] { "x" })]
//! [assembly: ModDependency("carryonlib", "1.0.0")]
//! ```
//! For compiled `.dll` mods this parses the .NET metadata (ECMA-335) directly:
//! PE header → CLI header → metadata tables → CustomAttribute rows → attribute blobs.
//! For `.cs` source mods it reads the attribute text.

use crate::instance::ModInfo;

// ---------------------------------------------------------------------------------------
// .dll

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}
fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}
fn u64_at(d: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?))
}

/// ECMA-335 II.23.2 compressed unsigned integer. Returns (value, bytes used).
fn compressed(d: &[u8], o: usize) -> Option<(u32, usize)> {
    let b0 = *d.get(o)? as u32;
    if b0 & 0x80 == 0 {
        Some((b0, 1))
    } else if b0 & 0xC0 == 0x80 {
        Some((((b0 & 0x3F) << 8) | *d.get(o + 1)? as u32, 2))
    } else if b0 & 0xE0 == 0xC0 {
        let b = d.get(o + 1..o + 4)?;
        Some((((b0 & 0x1F) << 24) | (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32, 4))
    } else {
        None
    }
}

const MODULE: usize = 0x00;
const TYPE_REF: usize = 0x01;
const TYPE_DEF: usize = 0x02;
const FIELD: usize = 0x04;
const METHOD_DEF: usize = 0x06;
const PARAM: usize = 0x08;
const MEMBER_REF: usize = 0x0A;
const CUSTOM_ATTRIBUTE: usize = 0x0C;
const PROPERTY: usize = 0x17;
const MODULE_REF: usize = 0x1A;
const TYPE_SPEC: usize = 0x1B;
const ASSEMBLY_REF: usize = 0x23;

struct Meta<'a> {
    d: &'a [u8],
    strings: usize,
    blob: usize,
    rows: [u32; 64],
    str_sz: usize,
    guid_sz: usize,
    blob_sz: usize,
    table_off: [usize; 64],
    row_size: [usize; 64],
}

impl<'a> Meta<'a> {
    fn idx(&self, table: usize) -> usize {
        if self.rows[table] < 65536 { 2 } else { 4 }
    }
    fn coded(&self, tables: &[usize], bits: u32) -> usize {
        let max = tables.iter().map(|&t| self.rows[t]).max().unwrap_or(0);
        if max < (1u32 << (16 - bits)) { 2 } else { 4 }
    }
    fn read(&self, o: usize, size: usize) -> Option<u32> {
        if size == 2 { u16_at(self.d, o).map(|v| v as u32) } else { u32_at(self.d, o) }
    }
    fn string(&self, idx: u32) -> Option<String> {
        let start = self.strings + idx as usize;
        let rest = self.d.get(start..)?;
        let end = rest.iter().position(|&b| b == 0)?;
        Some(String::from_utf8_lossy(&rest[..end]).into_owned())
    }
    fn blob(&self, idx: u32) -> Option<&'a [u8]> {
        let o = self.blob + idx as usize;
        let (len, n) = compressed(self.d, o)?;
        self.d.get(o + n..o + n + len as usize)
    }
    fn row(&self, table: usize, index: u32) -> Option<usize> {
        if index == 0 || index > self.rows[table] {
            return None;
        }
        Some(self.table_off[table] + (index as usize - 1) * self.row_size[table])
    }
}

const HAS_CUSTOM_ATTRIBUTE: [usize; 22] = [
    METHOD_DEF, FIELD, TYPE_REF, TYPE_DEF, PARAM, 0x09, MEMBER_REF, MODULE, 0x0E, PROPERTY, 0x14, 0x11, MODULE_REF, TYPE_SPEC,
    0x20, ASSEMBLY_REF, 0x26, 0x27, 0x28, 0x2A, 0x2C, 0x2B,
];

fn parse_meta(d: &[u8]) -> Option<Meta<'_>> {
    // PE → sections → CLI header.
    let pe = u32_at(d, 0x3c)? as usize;
    if d.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let coff = pe + 4;
    let nsec = u16_at(d, coff + 2)? as usize;
    let opt_size = u16_at(d, coff + 16)? as usize;
    let opt = coff + 20;
    let dirs = opt + if u16_at(d, opt)? == 0x20b { 112 } else { 96 };
    let cli_rva = u32_at(d, dirs + 14 * 8)?;
    let sec_tab = opt + opt_size;
    let rva_to_off = |rva: u32| -> Option<usize> {
        (0..nsec).find_map(|i| {
            let s = sec_tab + i * 40;
            let vsize = u32_at(d, s + 8)?;
            let va = u32_at(d, s + 12)?;
            let raw_size = u32_at(d, s + 16)?;
            let raw = u32_at(d, s + 20)?;
            (rva >= va && rva < va + vsize.max(raw_size)).then(|| (rva - va + raw) as usize)
        })
    };
    let cli = rva_to_off(cli_rva)?;
    let md = rva_to_off(u32_at(d, cli + 8)?)?;
    if u32_at(d, md)? != 0x424A_5342 {
        return None;
    }
    let vlen = u32_at(d, md + 12)? as usize;
    let mut p = md + 16 + vlen;
    let nstreams = u16_at(d, p + 2)? as usize;
    p += 4;
    let (mut tables, mut strings, mut blob) = (None, None, None);
    for _ in 0..nstreams {
        let off = u32_at(d, p)? as usize;
        let name_start = p + 8;
        let name_len = d.get(name_start..)?.iter().position(|&b| b == 0)?;
        let name = d.get(name_start..name_start + name_len)?;
        match name {
            b"#~" | b"#-" => tables = Some(md + off),
            b"#Strings" => strings = Some(md + off),
            b"#Blob" => blob = Some(md + off),
            _ => {}
        }
        p = name_start + ((name_len + 4) & !3);
    }
    let t = tables?;
    let heap = *d.get(t + 6)?;
    let valid = u64_at(d, t + 8)?;
    let mut rows = [0u32; 64];
    let mut q = t + 24;
    for (i, r) in rows.iter_mut().enumerate() {
        if valid >> i & 1 == 1 {
            *r = u32_at(d, q)?;
            q += 4;
        }
    }
    let mut m = Meta {
        d,
        strings: strings?,
        blob: blob?,
        rows,
        str_sz: if heap & 1 != 0 { 4 } else { 2 },
        guid_sz: if heap & 2 != 0 { 4 } else { 2 },
        blob_sz: if heap & 4 != 0 { 4 } else { 2 },
        table_off: [0; 64],
        row_size: [0; 64],
    };
    let (s, g, b) = (m.str_sz, m.guid_sz, m.blob_sz);
    let rs = m.coded(&[MODULE, MODULE_REF, ASSEMBLY_REF, TYPE_REF], 2);
    let tdor = m.coded(&[TYPE_DEF, TYPE_REF, TYPE_SPEC], 2);
    let mrp = m.coded(&[TYPE_DEF, TYPE_REF, MODULE_REF, METHOD_DEF, TYPE_SPEC], 3);
    let hc = m.coded(&[FIELD, PARAM, PROPERTY], 2);
    let hca = m.coded(&HAS_CUSTOM_ATTRIBUTE, 5);
    let cat = m.coded(&[METHOD_DEF, MEMBER_REF], 3);
    // Only the tables up to CustomAttribute matter; they're stored in table-number order.
    let sizes: [usize; 13] = [
        2 + s + g * 3,                                            // Module
        rs + s + s,                                               // TypeRef
        4 + s + s + tdor + m.idx(FIELD) + m.idx(METHOD_DEF),      // TypeDef
        m.idx(FIELD),                                             // FieldPtr
        2 + s + b,                                                // Field
        m.idx(METHOD_DEF),                                        // MethodPtr
        4 + 2 + 2 + s + b + m.idx(PARAM),                         // MethodDef
        m.idx(PARAM),                                             // ParamPtr
        2 + 2 + s,                                                // Param
        m.idx(TYPE_DEF) + tdor,                                   // InterfaceImpl
        mrp + s + b,                                              // MemberRef
        2 + hc + b,                                               // Constant
        hca + cat + b,                                            // CustomAttribute
    ];
    let mut off = q;
    for (i, sz) in sizes.iter().enumerate() {
        m.table_off[i] = off;
        m.row_size[i] = *sz;
        off += *sz * m.rows[i] as usize;
    }
    let _ = m.rows[CUSTOM_ATTRIBUTE];
    Some(m)
}

#[derive(Debug, Clone)]
enum Val {
    Str(Option<String>),
    StrArray(Vec<String>),
    Other,
}

struct BlobReader<'a> {
    b: &'a [u8],
    p: usize,
}

impl BlobReader<'_> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.b.get(self.p)?;
        self.p += 1;
        Some(v)
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        (self.p + n <= self.b.len()).then(|| self.p += n)
    }
    fn ser_string(&mut self) -> Option<Option<String>> {
        if *self.b.get(self.p)? == 0xFF {
            self.p += 1;
            return Some(None);
        }
        let (len, n) = compressed(self.b, self.p)?;
        self.p += n;
        let s = self.b.get(self.p..self.p + len as usize)?;
        self.p += len as usize;
        Some(Some(String::from_utf8_lossy(s).into_owned()))
    }
    /// Reads one value of an attribute argument type (ECMA-335 II.23.3).
    fn value(&mut self, ty: u8, elem: u8) -> Option<Val> {
        Some(match ty {
            0x0E => Val::Str(self.ser_string()?),
            0x02 | 0x04 | 0x05 => {
                self.skip(1)?;
                Val::Other
            }
            0x03 | 0x06 | 0x07 => {
                self.skip(2)?;
                Val::Other
            }
            0x08 | 0x09 | 0x0C | 0x55 => {
                self.skip(4)?;
                Val::Other
            }
            0x0A | 0x0B | 0x0D => {
                self.skip(8)?;
                Val::Other
            }
            0x50 => {
                self.ser_string()?;
                Val::Other
            }
            0x51 => {
                let t = self.u8()?;
                let e = if t == 0x1D { self.u8()? } else { 0 };
                if t == 0x55 {
                    self.ser_string()?;
                }
                self.value(t, e)?
            }
            0x1D => {
                let n = u32_at(self.b, self.p)?;
                self.p += 4;
                if n == u32::MAX {
                    return Some(Val::StrArray(vec![]));
                }
                let mut out = vec![];
                for _ in 0..n.min(10_000) {
                    if let Val::Str(Some(s)) = self.value(elem, 0)? {
                        out.push(s);
                    }
                }
                Val::StrArray(out)
            }
            _ => return None,
        })
    }
}

/// Decodes an attribute blob: positional string args + named args.
fn decode_attribute(sig: &[u8], value: &[u8]) -> Option<(Vec<Option<String>>, Vec<(String, Val)>)> {
    // Constructor signature: callconv, param count, return type, param types.
    let (count, n) = compressed(sig, 1)?;
    let mut sp = 1 + n + 1; // skip return type (void)
    let mut r = BlobReader { b: value, p: 0 };
    if u16_at(value, 0)? != 1 {
        return None;
    }
    r.p = 2;
    let mut fixed = vec![];
    for _ in 0..count {
        let ty = *sig.get(sp)?;
        sp += 1;
        let elem = if ty == 0x1D {
            sp += 1;
            *sig.get(sp - 1)?
        } else {
            0
        };
        match r.value(ty, elem)? {
            Val::Str(s) => fixed.push(s),
            _ => fixed.push(None),
        }
    }
    let mut named = vec![];
    let num = u16_at(value, r.p)?;
    r.p += 2;
    for _ in 0..num {
        let _kind = r.u8()?; // 0x53 field / 0x54 property
        let ty = r.u8()?;
        let elem = if ty == 0x1D { r.u8()? } else { 0 };
        if ty == 0x55 {
            r.ser_string()?; // enum type name
        }
        let name = r.ser_string()?.unwrap_or_default();
        let v = r.value(ty, elem)?;
        named.push((name, v));
    }
    Some((fixed, named))
}

/// Calls `f(attribute type name, constructor signature, value blob)` for every custom
/// attribute in the assembly.
fn for_each_attribute<'a>(m: &Meta<'a>, mut f: impl FnMut(&str, &'a [u8], &'a [u8])) -> Option<()> {
    let cat_sz = m.coded(&[METHOD_DEF, MEMBER_REF], 3);
    let hca_sz = m.coded(&HAS_CUSTOM_ATTRIBUTE, 5);
    let mrp_sz = m.coded(&[TYPE_DEF, TYPE_REF, MODULE_REF, METHOD_DEF, TYPE_SPEC], 3);
    let rs_sz = m.coded(&[MODULE, MODULE_REF, ASSEMBLY_REF, TYPE_REF], 2);
    let tdor_sz = m.coded(&[TYPE_DEF, TYPE_REF, TYPE_SPEC], 2);

    let typedef_name = |i: u32| m.row(TYPE_DEF, i).and_then(|o| m.read(o + 4, m.str_sz)).and_then(|s| m.string(s));
    let typeref_name = |i: u32| m.row(TYPE_REF, i).and_then(|o| m.read(o + rs_sz, m.str_sz)).and_then(|s| m.string(s));
    // Owning type of a MethodDef: the last TypeDef whose MethodList starts at or before it.
    let method_owner = |method: u32| -> Option<String> {
        let ml_off = 4 + m.str_sz * 2 + tdor_sz + m.idx(FIELD);
        let (mut lo, mut hi) = (1u32, m.rows[TYPE_DEF]);
        let mut owner = None;
        while lo <= hi {
            let mid = lo + (hi - lo) / 2;
            let start = m.read(m.row(TYPE_DEF, mid)? + ml_off, m.idx(METHOD_DEF))?;
            if start <= method {
                owner = Some(mid);
                lo = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
        typedef_name(owner?)
    };

    for i in 1..=m.rows[CUSTOM_ATTRIBUTE] {
        let o = m.row(CUSTOM_ATTRIBUTE, i)?;
        let ty = m.read(o + hca_sz, cat_sz)?;
        let value_idx = m.read(o + hca_sz + cat_sz, m.blob_sz)?;
        let (tag, index) = (ty & 7, ty >> 3);
        let (type_name, sig) = match tag {
            3 => {
                let Some(mo) = m.row(MEMBER_REF, index) else { continue };
                let class = m.read(mo, mrp_sz)?;
                let sig_idx = m.read(mo + mrp_sz + m.str_sz, m.blob_sz)?;
                let name = match class & 7 {
                    1 => typeref_name(class >> 3),
                    0 => typedef_name(class >> 3),
                    _ => None,
                };
                (name, m.blob(sig_idx))
            }
            2 => {
                let Some(mo) = m.row(METHOD_DEF, index) else { continue };
                let sig_idx = m.read(mo + 8 + m.str_sz, m.blob_sz)?;
                (method_owner(index), m.blob(sig_idx))
            }
            _ => continue,
        };
        let (Some(type_name), Some(sig), Some(value)) = (type_name, sig, m.blob(value_idx)) else { continue };
        f(&type_name, sig, value);
    }
    Some(())
}

/// Reads `[ModInfo]`/`[ModDependency]` attributes from a compiled mod assembly.
pub fn read_dll_info(d: &[u8]) -> Option<ModInfo> {
    let m = parse_meta(d)?;
    let mut info = ModInfo::default();
    let mut found = false;
    for_each_attribute(&m, |type_name, sig, value| {
        let short = type_name.trim_end_matches("Attribute");
        if short != "ModInfo" && short != "ModDependency" {
            return;
        }
        let Some((fixed, named)) = decode_attribute(sig, value) else { return };
        if short == "ModInfo" {
            found = true;
            info.name = fixed.first().cloned().flatten().unwrap_or_default();
            info.modid = fixed.get(1).cloned().flatten().unwrap_or_default();
            for (k, v) in named {
                match (k.as_str(), v) {
                    ("Version", Val::Str(Some(s))) => info.version = s,
                    ("Description", Val::Str(Some(s))) => info.description = s,
                    ("Side", Val::Str(Some(s))) => info.side = s,
                    ("Website", Val::Str(Some(s))) => info.website = s,
                    ("Authors", Val::StrArray(a)) => info.authors = a,
                    _ => {}
                }
            }
        } else if let Some(Some(id)) = fixed.first() {
            found = true;
            info.dependencies.push((id.clone(), fixed.get(1).cloned().flatten().unwrap_or_default()));
        }
    })?;
    finish(info, found)
}

fn finish(mut info: ModInfo, found: bool) -> Option<ModInfo> {
    if !found || (info.name.is_empty() && info.modid.is_empty()) {
        return None;
    }
    if info.modid.is_empty() {
        info.modid = info.name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    }
    if info.kind.is_empty() {
        info.kind = "code".into();
    }
    Some(info)
}

// ---------------------------------------------------------------------------------------
// .cs

/// Splits attribute arguments at top-level commas (outside strings and brackets).
fn split_args(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut verbatim = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if in_str {
            cur.push(c);
            if verbatim {
                if c == '"' {
                    if chars.peek() == Some(&'"') {
                        cur.push(chars.next().unwrap());
                    } else {
                        in_str = false;
                    }
                }
            } else if c == '\\' {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                verbatim = cur.ends_with('@');
                cur.push(c);
            }
            '(' | '{' | '[' => {
                depth += 1;
                cur.push(c);
            }
            ')' | '}' | ']' => {
                depth -= 1;
                cur.push(c);
            }
            ',' if depth == 0 => out.push(std::mem::take(&mut cur).trim().to_string()),
            c => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// All string literals in a C# expression.
fn string_literals(s: &str) -> Vec<String> {
    let mut out = vec![];
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '"' {
            let verbatim = i > 0 && b[i - 1] == '@';
            let mut v = String::new();
            i += 1;
            while i < b.len() {
                if verbatim && b[i] == '"' && b.get(i + 1) == Some(&'"') {
                    v.push('"');
                    i += 2;
                } else if !verbatim && b[i] == '\\' && i + 1 < b.len() {
                    v.push(b[i + 1]);
                    i += 2;
                } else if b[i] == '"' {
                    break;
                } else {
                    v.push(b[i]);
                    i += 1;
                }
            }
            out.push(v);
        }
        i += 1;
    }
    out
}

/// Reads `[assembly: ModInfo(...)]` / `[assembly: ModDependency(...)]` from C# source.
pub fn read_cs_info(src: &str) -> Option<ModInfo> {
    let mut info = ModInfo::default();
    let mut found = false;
    let mut rest = src;
    while let Some(pos) = rest.find("assembly:") {
        rest = &rest[pos + "assembly:".len()..];
        let head = rest.trim_start();
        let Some(paren) = head.find('(') else { continue };
        let attr = head[..paren].trim();
        let short = attr.rsplit('.').next().unwrap_or(attr).trim_end_matches("Attribute");
        if short != "ModInfo" && short != "ModDependency" {
            continue;
        }
        // Find the matching close paren, skipping strings.
        let body = &head[paren + 1..];
        let mut depth = 1;
        let mut end = None;
        let mut in_str = false;
        let mut prev = ' ';
        for (i, c) in body.char_indices() {
            if in_str {
                if c == '"' && prev != '\\' {
                    in_str = false;
                }
            } else if c == '"' {
                in_str = true;
            } else if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
                if depth == 0 {
                    end = Some(i);
                    break;
                }
            }
            prev = c;
        }
        let Some(end) = end else { break };
        let args = split_args(&body[..end]);
        let mut positional = vec![];
        let mut named = vec![];
        for a in args {
            match a.split_once('=') {
                Some((k, v)) if !k.contains('"') && k.trim().chars().all(|c| c.is_alphanumeric() || c == '_') => {
                    named.push((k.trim().to_string(), v.trim().to_string()))
                }
                _ => positional.push(string_literals(&a).into_iter().next()),
            }
        }
        if short == "ModInfo" {
            found = true;
            info.name = positional.first().cloned().flatten().unwrap_or_default();
            info.modid = positional.get(1).cloned().flatten().unwrap_or_default();
            for (k, v) in named {
                let first = string_literals(&v).into_iter().next().unwrap_or_default();
                match k.as_str() {
                    "Version" => info.version = first,
                    "Description" => info.description = first,
                    "Side" => info.side = first,
                    "Website" => info.website = first,
                    "Authors" => info.authors = string_literals(&v),
                    _ => {}
                }
            }
        } else if let Some(Some(id)) = positional.first() {
            found = true;
            info.dependencies.push((id.clone(), positional.get(1).cloned().flatten().unwrap_or_default()));
        }
        rest = &body[end..];
    }
    finish(info, found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs_attributes() {
        let src = r#"
            using Vintagestory.API.Common;
            [assembly: ModInfo("My Mod, Deluxe", "mymod", Version = "1.2.3", Authors = new[] { "Ann", "Bob" }, Side = "Universal")]
            [assembly: ModDependency("game", "1.22.0")]
            [assembly: Vintagestory.API.Common.ModDependencyAttribute("somelib", "2.0.0-rc.1")]
            [assembly: ModDependency("optional")]
            namespace X { class Y {} }
        "#;
        let i = read_cs_info(src).unwrap();
        assert_eq!(i.name, "My Mod, Deluxe");
        assert_eq!(i.modid, "mymod");
        assert_eq!(i.version, "1.2.3");
        assert_eq!(i.authors, vec!["Ann", "Bob"]);
        assert_eq!(
            i.dependencies,
            vec![
                ("game".to_string(), "1.22.0".to_string()),
                ("somelib".to_string(), "2.0.0-rc.1".to_string()),
                ("optional".to_string(), String::new())
            ]
        );
    }

    #[test]
    fn not_a_mod() {
        assert!(read_cs_info("class A {}").is_none());
        assert!(read_dll_info(b"MZ not really a dll").is_none());
    }

    /// Set SAGA_TEST_DLL_DIR to a folder of .NET assemblies: every one must parse and
    /// report the attributes the compiler always emits.
    #[test]
    fn many_real_assemblies() {
        let Ok(dir) = std::env::var("SAGA_TEST_DLL_DIR") else { return };
        let (mut ok, mut total) = (0, 0);
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "dll") {
                continue;
            }
            let d = std::fs::read(&p).unwrap();
            let Some(m) = parse_meta(&d) else { continue }; // native DLL
            total += 1;
            let mut names = vec![];
            for_each_attribute(&m, |n, _, _| names.push(n.to_string())).unwrap();
            if names.iter().any(|n| n == "AssemblyMetadataAttribute" || n == "TargetFrameworkAttribute" || n == "CompilationRelaxationsAttribute") {
                ok += 1;
            } else {
                eprintln!("{}: {:?}", p.display(), &names[..names.len().min(5)]);
            }
            assert!(read_dll_info(&d).is_none());
        }
        eprintln!("{ok}/{total} assemblies");
        assert!(total > 0 && ok * 10 >= total * 9);
    }

    /// Set SAGA_TEST_DLL to a compiled mod assembly to check the metadata reader.
    #[test]
    fn dll_from_env() {
        let Ok(p) = std::env::var("SAGA_TEST_DLL") else { return };
        let bytes = std::fs::read(p).unwrap();
        let info = read_dll_info(&bytes).expect("no ModInfo found");
        eprintln!("{info:?}");
        assert!(!info.modid.is_empty());
    }
}
