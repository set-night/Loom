use crate::{Record, Trust, Value, changes::{self, signing, storage::write_atomically}};
use loom_wire_bytes::sha256;
use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}, rc::Rc, sync::Mutex};

pub const CACHE_VERSION: i64 = 3;
pub const MAX_CACHE_BYTES: usize = 16 << 20;
pub const MAX_HEADER_BYTES: usize = 256 << 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheBuild { pub abi: String, pub trust: Trust, pub refuses_sensitive: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheLimits { pub file: usize, pub header: usize }

impl Default for CacheLimits {
    fn default() -> Self { Self { file: MAX_CACHE_BYTES, header: MAX_HEADER_BYTES } }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompiledEntry { File { served_key: String, key: String }, Served { served_key: String, key: String }, Failure { served_key: String, key: String, reason: String }, Memory(Vec<u8>) }

impl CompiledEntry {
    fn fields(&self) -> Option<Vec<String>> {
        match self {
            Self::File { served_key, key } if !key.is_empty() => Some(vec!["file".into(), served_key.clone(), key.clone()]),
            Self::Served { served_key, key } => Some(vec!["served".into(), served_key.clone(), key.clone()]),
            Self::Failure { served_key, key, reason } if !key.is_empty() => Some(vec!["failure".into(), served_key.clone(), key.clone(), reason.clone()]),
            _ => None,
        }
    }
    pub fn from_fields(fields: &[Value]) -> Option<Self> {
        let text = |at: usize| fields.get(at)?.as_str().map(str::to_owned);
        match (fields.first()?.as_str()?, fields.len()) {
            ("file", 3) if !text(2)?.is_empty() => Some(Self::File { served_key: text(1)?, key: text(2)? }),
            ("served", 3) => Some(Self::Served { served_key: text(1)?, key: text(2)? }),
            ("failure", 4) if !text(2)?.is_empty() => Some(Self::Failure { served_key: text(1)?, key: text(2)?, reason: text(3)? }),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchTable { pub key: String, pub components: String, pub entries: BTreeMap<String, CompiledEntry>, pub ineligible: BTreeSet<String> }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheHeader { Entry { id: String, key: String, modules: BTreeMap<String, String>, bytes: Option<usize>, body: Option<String>, failure: Option<String>, unchanged: bool }, Index { abi: String, trust: i64, sensitive: bool, prelude: String, components: String, entries: BTreeMap<String, CompiledEntry>, ineligible: BTreeSet<String> } }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheRecord { pub header: CacheHeader, pub body: Vec<u8> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadMode { Header, Full }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheRead { Header(CacheHeader), Full(CacheRecord), Miss }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RetentionPlan { pub evictions: usize, pub replace: bool, pub retain: bool }

pub struct PreludeCache { own: PathBuf, bundled: Option<PathBuf>, build: CacheBuild, own_key: Vec<u8>, bundled_key: Vec<u8>, limits: CacheLimits, damaged: Mutex<BTreeSet<String>> }

impl PreludeCache {
    pub fn new(own: impl Into<PathBuf>, bundled: Option<PathBuf>, build: CacheBuild, own_key: Vec<u8>, bundled_key: Vec<u8>) -> Self { Self { own: own.into(), bundled, build, own_key, bundled_key, limits: CacheLimits::default(), damaged: Mutex::new(BTreeSet::new()) } }
    pub fn with_limits(mut self, limits: CacheLimits) -> Self { self.limits = limits; self }
    pub fn own_path(&self, name: &str) -> PathBuf { self.own.join(name) }
    pub fn response_bytes(read: CacheRead) -> Option<Vec<u8>> {
        match read {
            CacheRead::Miss => None,
            CacheRead::Header(header) => encode_header(&header).ok().and_then(|json| payload(&json, &[], CacheLimits::default())),
            CacheRead::Full(record) => encode_header(&record.header).ok().and_then(|json| payload(&json, &record.body, CacheLimits::default())),
        }
    }
    pub fn cache_key(&self, id: &str, source: &[u8], prelude: &str, keeps_sensitive: bool) -> String {
        let sensitive = if self.build.refuses_sensitive && !keeps_sensitive { "refuses sensitive" } else { "allows sensitive" };
        let text = format!("loom-user-prelude-v{}\n{}\ntrust {}\n{}\n{}\n{}\n{}", CACHE_VERSION, self.build.abi, self.build.trust as i64, sensitive, id, prelude, hex(&sha256::digest(source)));
        hex(&sha256::digest(text.as_bytes()))
    }
    pub fn cache_path(&self, key: &str) -> PathBuf {
        if let Some(bundled) = &self.bundled { let path = bundled.join(format!("{key}.loomc")); if !self.damaged.lock().unwrap().contains(key) && regular_size(&path, self.limits.file).is_some() { return path; } }
        self.own.join(format!("{key}.loomc"))
    }
    pub fn index_path(&self, name: &str, stale: bool) -> Option<PathBuf> {
        let own = self.own.join(name);
        if !stale && regular_size(&own, self.limits.file).is_some() { return Some(own); }
        if !stale { if let Some(bundled) = &self.bundled { let path = bundled.join(name); if regular_size(&path, self.limits.file).is_some() { return Some(path); } } }
        stale.then_some(own)
    }
    pub fn record(&self, compiled: CompiledEntry, id: &str, key: &str, modules: BTreeMap<String, String>) -> Option<CacheRecord> {
        let (body, failure, unchanged) = match compiled { CompiledEntry::Memory(body) => (body, None, false), CompiledEntry::Failure { reason, .. } => (Vec::new(), Some(reason), false), CompiledEntry::Served { .. } => (Vec::new(), None, true), CompiledEntry::File { .. } => return None };
        Some(CacheRecord { header: CacheHeader::Entry { id: id.into(), key: key.into(), modules, bytes: (!body.is_empty() || failure.is_none() && !unchanged).then_some(body.len()), body: (!body.is_empty() || failure.is_none() && !unchanged).then(|| hex(&sha256::digest(&body))), failure, unchanged }, body })
    }
    pub fn launch_index(&self, table: &LaunchTable) -> Option<CacheRecord> {
        let entries = table.entries.iter().filter_map(|(id, entry)| entry.fields().map(|fields| (id.clone(), fields_to_entry(&fields)))).collect::<BTreeMap<_, _>>();
        if entries.is_empty() { return None; }
        Some(CacheRecord { header: CacheHeader::Index { abi: self.build.abi.clone(), trust: self.build.trust as i64, sensitive: self.build.refuses_sensitive, prelude: table.key.clone(), components: table.components.clone(), entries: table.entries.clone(), ineligible: table.ineligible.clone() }, body: Vec::new() })
    }
    pub fn write(&self, path: &Path, record: &CacheRecord) -> bool {
        if self.bundled.as_ref().is_some_and(|folder| path.starts_with(folder)) { return false; }
        let Ok(json) = encode_header(&record.header) else { return false; };
        let Some(payload) = payload(&json, &record.body, self.limits) else { return false; };
        let Some(parent) = path.parent() else { return false; };
        if fs::create_dir_all(parent).is_err() { return false; }
        if write_atomically(path, &payload).is_err() { return false; }
        let signature = signing::mac(&self.own_key, &path.file_name().unwrap_or_default().to_string_lossy(), &json);
        write_atomically(&changes::storage::signature_path(path), &signing::encode(&signature)).is_ok()
    }
    pub fn read(&self, path: &Path, mode: ReadMode) -> CacheRead {
        let Some(size) = regular_size(path, self.limits.file) else { return CacheRead::Miss };
        let Ok(mut file) = fs::File::open(path) else { return CacheRead::Miss };
        let mut prefix = [0; 4];
        if std::io::Read::read_exact(&mut file, &mut prefix).is_err() { return CacheRead::Miss; }
        let length = u32::from_be_bytes(prefix) as usize;
        if !(1..=self.limits.header).contains(&length) || length + 4 > size as usize { return CacheRead::Miss; }
        let mut json = vec![0; length];
        if std::io::Read::read_exact(&mut file, &mut json).is_err() { return CacheRead::Miss; }
        let key = self.bundled.as_ref().is_some_and(|folder| path.starts_with(folder)).then_some(&self.bundled_key).unwrap_or(&self.own_key);
        if !verify(key, path, &json) { return CacheRead::Miss; }
        let Some(header) = decode_header(&json) else { return CacheRead::Miss };
        if mode == ReadMode::Header { return CacheRead::Header(header); }
        let mut body = Vec::new();
        if std::io::Read::read_to_end(&mut file, &mut body).is_err() || 4 + length + body.len() != size as usize { return CacheRead::Miss; }
        if let CacheHeader::Entry { bytes: Some(bytes), body: Some(digest), .. } = &header { if *bytes != body.len() || *digest != hex(&sha256::digest(&body)) { return CacheRead::Miss; } }
        CacheRead::Full(CacheRecord { header, body })
    }
    pub fn discard(&self, key: &str) {
        let path = self.cache_path(key);
        if self.bundled.as_ref().is_some_and(|folder| path.starts_with(folder)) { self.damaged.lock().unwrap().insert(key.into()); return; }
        let _ = fs::remove_file(&path); let _ = fs::remove_file(changes::storage::signature_path(&path));
    }
    pub fn clean(&self, active: &BTreeSet<String>, older: &[BTreeSet<String>], recent: &[(String, BTreeSet<String>)], directory: &Path) {
        let keep = kept_files(active, older, recent, 32 << 20, |key| regular_size(&directory.join(format!("{key}.loomc")), self.limits.file).map(|n| n as usize));
        let Ok(names) = fs::read_dir(directory) else { return };
        for item in names.flatten() { let path = item.path(); let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue }; if let Some(key) = cache_key(name) { if !keep.contains(&key) && regular_size(&path, self.limits.file).is_some() { let _ = fs::remove_file(&path); } } }
    }
    pub fn retention(costs: &[i64], previous: isize, cost: i64, max_count: isize, max_cost: i64, evicting: bool) -> RetentionPlan {
        let limit = max_count.max(0) as usize; let mut bytes = i128::from(cost) + costs.iter().map(|&v| i128::from(v)).sum::<i128>();
        if !evicting && (costs.len() >= limit || bytes > i128::from(max_cost)) { return RetentionPlan::default(); }
        let replaced = costs.get(previous as usize); let mut plan = RetentionPlan { replace: replaced.is_some(), retain: cost <= max_cost && limit > 0, ..Default::default() }; if !plan.retain { return plan; }
        let mut count = costs.len(); if let Some(&old) = replaced { bytes -= i128::from(old); count -= 1; }
        for (index, &victim) in costs.iter().enumerate() { if count < limit && bytes <= i128::from(max_cost) { break } if index != previous as usize { count -= 1; bytes -= i128::from(victim); plan.evictions += 1; } }
        plan
    }
}

fn fields_to_entry(fields: &[String]) -> CompiledEntry { match fields[0].as_str() { "file" => CompiledEntry::File { served_key: fields[1].clone(), key: fields[2].clone() }, "served" => CompiledEntry::Served { served_key: fields[1].clone(), key: fields[2].clone() }, _ => CompiledEntry::Failure { served_key: fields[1].clone(), key: fields[2].clone(), reason: fields[3].clone() } } }
fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
fn regular_size(path: &Path, limit: usize) -> Option<u64> { changes::storage::regular_size(path).filter(|&n| n <= limit as u64) }
fn payload(json: &[u8], body: &[u8], limits: CacheLimits) -> Option<Vec<u8>> { if !(1..=limits.header).contains(&json.len()) { return None } let size = 4usize.checked_add(json.len())?.checked_add(body.len())?; (size <= limits.file).then(|| { let mut out = Vec::with_capacity(size); out.extend_from_slice(&(json.len() as u32).to_be_bytes()); out.extend_from_slice(json); out.extend_from_slice(body); out }) }
fn verify(key: &[u8], path: &Path, json: &[u8]) -> bool { let Ok(sidecar) = fs::read(changes::storage::signature_path(path)) else { return false }; let Some(stored) = signing::decode(&sidecar) else { return false }; signing::equal(&stored, &signing::mac(key, &path.file_name().unwrap_or_default().to_string_lossy(), json)) }
fn value_record(pairs: Vec<(&str, Value)>) -> Record { Record::from_pairs(pairs.into_iter().map(|(k, v)| (Rc::from(k), v))) }
fn encode_header(header: &CacheHeader) -> Result<Vec<u8>, ()> { let record = match header { CacheHeader::Entry { id, key, modules, bytes, body, failure, unchanged } => { let mut fields = vec![("v", Value::Int(CACHE_VERSION)), ("id", Value::string(id)), ("key", Value::string(key)), ("modules", Value::Record(value_record(modules.iter().map(|(k,v)| (k.as_str(), Value::string(v))).collect())))]; if let (Some(bytes), Some(body)) = (bytes, body) { fields.push(("bytes", Value::Int(*bytes as i64))); fields.push(("body", Value::string(body))); } if let Some(reason) = failure { fields.push(("failure", Value::string(reason))); } if *unchanged { fields.push(("unchanged", Value::Bool(true))); } value_record(fields) }, CacheHeader::Index { abi, trust, sensitive, prelude, components, entries, ineligible } => { let listed = entries.iter().filter_map(|(id, e)| e.fields().map(|f| (id.as_str(), Value::list(f.into_iter().map(|s| Value::string(&s)).collect())))).collect::<Vec<_>>(); value_record(vec![("v", Value::Int(CACHE_VERSION)), ("abi", Value::string(abi)), ("trust", Value::Int(*trust)), ("sensitive", Value::Bool(*sensitive)), ("prelude", Value::string(prelude)), ("components", Value::string(components)), ("entries", Value::Record(value_record(listed))), ("ineligible", Value::list(ineligible.iter().map(|s| Value::string(s)).collect())), ("bytes", Value::Int(0)), ("body", Value::string(&hex(&sha256::digest(&[]))))]) } }; let mut text = String::new(); crate::json::write_value(&Value::Record(record), &mut text); Ok(text.into_bytes()) }
fn decode_header(bytes: &[u8]) -> Option<CacheHeader> { let value = crate::json::read(bytes, MAX_HEADER_BYTES, 32, true)?; let record = value.as_record()?; if record.get("v")?.as_int()? != CACHE_VERSION { return None } if let Some(id) = record.get("id").and_then(Value::as_str) { let key = record.get("key")?.as_str()?.to_owned(); let modules = record.get("modules")?.as_record()?.iter().map(|(k,v)| Some((k.to_string(), v.as_str()?.to_owned()))).collect::<Option<BTreeMap<_, _>>>()?; let failure = record.get("failure").and_then(Value::as_str).map(str::to_owned); let unchanged = record.get("unchanged").is_some(); let (bytes, body) = if failure.is_some() || unchanged { (None, None) } else { (Some(record.get("bytes")?.as_int()?.try_into().ok()?), Some(record.get("body")?.as_str()?.to_owned())) }; return Some(CacheHeader::Entry { id: id.into(), key, modules, bytes, body, failure, unchanged }); } let listed = record.get("entries")?.as_record()?; let entries = listed.iter().filter_map(|(id,v)| CompiledEntry::from_fields(v.as_list()?).map(|e| (id.to_string(), e))).collect(); let ineligible = record.get("ineligible").and_then(Value::as_list).map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default(); Some(CacheHeader::Index { abi: record.get("abi")?.as_str()?.into(), trust: record.get("trust")?.as_int()?, sensitive: record.get("sensitive")?.is_truthy(), prelude: record.get("prelude")?.as_str()?.into(), components: record.get("components")?.as_str()?.into(), entries, ineligible }) }
fn cache_key(name: &str) -> Option<String> { let base = name.strip_suffix(".sig").unwrap_or(name); let key = base.strip_suffix(".loomc")?; (!key.is_empty() || base == ".loomc").then(|| key.to_owned()) }
fn kept_files(active: &BTreeSet<String>, older: &[BTreeSet<String>], recent: &[(String, BTreeSet<String>)], budget: usize, size: impl Fn(&str) -> Option<usize>) -> BTreeSet<String> { let mut keep = active.clone(); let mut room = budget; for keys in older.iter().chain(recent.iter().map(|(_, keys)| keys)) { for key in keys { if keep.contains(key) { continue } if let Some(bytes) = size(key).filter(|&n| n > 0 && n <= room) { keep.insert(key.clone()); room -= bytes; } } } keep }

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    fn root() -> PathBuf { std::env::temp_dir().join(format!("loom-prelude-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())) }
    fn cache(root: &Path) -> PreludeCache { PreludeCache::new(root.join("own"), Some(root.join("bundled")), CacheBuild { abi: "abi-1".into(), trust: Trust::App, refuses_sensitive: false }, vec![7; 32], vec![0; 32]) }
    #[test] fn cache_limits_and_payload_are_bounded() { let c = cache(Path::new("/tmp")); assert!(payload(b"{}", &vec![0; MAX_CACHE_BYTES - 6], c.limits).is_some()); assert!(payload(b"{}", &vec![0; MAX_CACHE_BYTES - 5], c.limits).is_none()); }
    #[test] fn cache_round_trip_uses_exact_signed_header_and_body_hash() { let root = root(); let c = cache(&root); let path = root.join("own/a.loomc"); let record = c.record(CompiledEntry::Memory(b"compiled".to_vec()), "a", "k", BTreeMap::new()).unwrap(); assert!(c.write(&path, &record)); assert!(matches!(c.read(&path, ReadMode::Header), CacheRead::Header(_))); assert!(matches!(c.read(&path, ReadMode::Full), CacheRead::Full(_))); let mut bytes = fs::read(&path).unwrap(); *bytes.last_mut().unwrap() ^= 1; fs::write(&path, bytes).unwrap(); assert_eq!(c.read(&path, ReadMode::Full), CacheRead::Miss); let _ = fs::remove_dir_all(root); }
    #[test] fn cache_key_matches_the_swift_v3_value() { let c = cache(Path::new("/tmp")); let expected = "loom-user-prelude-v3\nabi-1\ntrust 2\nallows sensitive\na\np\n".to_owned() + &hex(&sha256::digest(b"Text(1)")); assert_eq!(c.cache_key("a", b"Text(1)", "p", false), hex(&sha256::digest(expected.as_bytes()))); }
    #[test] fn a_missing_or_wrong_typed_modules_field_is_a_miss() { let root = root(); let c = cache(&root); let path = root.join("own/a.loomc"); let record = c.record(CompiledEntry::Memory(b"compiled".to_vec()), "a", "k", BTreeMap::new()).unwrap(); assert!(c.write(&path, &record)); let mut bytes = fs::read(&path).unwrap(); let json_len = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize; let json = String::from_utf8(bytes[4..4 + json_len].to_vec()).unwrap().replace("\"modules\":{}", "\"modules\":[]"); let mut payload = (json.len() as u32).to_be_bytes().to_vec(); payload.extend_from_slice(json.as_bytes()); payload.extend_from_slice(b"compiled"); fs::write(&path, payload).unwrap(); assert_eq!(c.read(&path, ReadMode::Full), CacheRead::Miss); let _ = fs::remove_dir_all(root); }
    #[test] fn launch_index_round_trips_the_swift_values() { let root = root(); let c = cache(&root); let table = LaunchTable { key: "prelude".into(), components: "/skins/ocean.loomskin".into(), entries: BTreeMap::from([(String::from("settings.main"), CompiledEntry::File { served_key: "s1".into(), key: "k1".into() }), (String::from("settings.rows"), CompiledEntry::Served { served_key: "s2".into(), key: "".into() }), (String::from("chat.list"), CompiledEntry::Failure { served_key: "".into(), key: "k3".into(), reason: "unknown name".into() })]), ineligible: BTreeSet::from([String::from("auth.code")]) }; let path = root.join("own/launch.index"); assert!(c.write(&path, &c.launch_index(&table).unwrap())); assert!(matches!(c.read(&path, ReadMode::Header), CacheRead::Header(CacheHeader::Index { .. }))); let _ = fs::remove_dir_all(root); }
    #[test] fn empty_half_written_unreadable_link_and_wrong_signature_are_misses() { let root = root(); let c = cache(&root); let path = root.join("own/a.loomc"); fs::create_dir_all(path.parent().unwrap()).unwrap(); fs::write(&path, []).unwrap(); assert_eq!(c.read(&path, ReadMode::Header), CacheRead::Miss); fs::write(&path, [0,0,0,5, b'{']).unwrap(); assert_eq!(c.read(&path, ReadMode::Header), CacheRead::Miss); fs::write(path.with_extension("loomc.sig"), b"bad").unwrap(); #[cfg(unix)] { std::os::unix::fs::symlink(root.join("own"), &path).ok(); assert_eq!(c.read(&path, ReadMode::Header), CacheRead::Miss); } let _ = fs::remove_dir_all(root); }
    #[test] fn bundled_is_read_first_and_never_written_or_deleted() { let root = root(); let c = cache(&root); let path = root.join("bundled/a.loomc"); let record = c.record(CompiledEntry::Memory(b"x".to_vec()), "a", "k", BTreeMap::new()).unwrap(); fs::create_dir_all(path.parent().unwrap()).unwrap(); assert!(!c.write(&path, &record)); assert_eq!(c.cache_path("a"), root.join("own/a.loomc")); let _ = fs::remove_dir_all(root); }
    #[test] fn retention_and_cleanup_keep_active_then_older_within_32_mib() { let root = root(); let c = cache(&root); let mut active = BTreeSet::from(["active".into()]); let older = vec![BTreeSet::from(["old".into(), "active".into()]), BTreeSet::from(["small".into()])]; let recent = vec![("skin".into(), BTreeSet::from(["recent".into()]))]; fs::create_dir_all(root.join("own")).unwrap(); for key in ["active", "old", "small", "recent", "gone"] { fs::write(root.join("own").join(format!("{key}.loomc")), vec![0; 4]).unwrap(); } c.clean(&active, &older, &recent, &root.join("own")); assert!(root.join("own/active.loomc").exists()); assert!(!root.join("own/gone.loomc").exists()); active.insert("old".into()); assert!(PreludeCache::retention(&[3,3,3], -1, 7, 8, 10, true).evictions == 2); let _ = fs::remove_dir_all(root); }
}
