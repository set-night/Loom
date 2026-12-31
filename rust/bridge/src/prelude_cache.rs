use loom_compiler::{json, prelude_cache::{CacheBuild, CacheRead, CompiledEntry, LaunchTable, PreludeCache, ReadMode}, Trust, Value};
use std::{collections::{BTreeMap, BTreeSet}, path::PathBuf};

use crate::{bytes, keep, with, LoomBridgeAnswer, DONE, REFUSED};

fn fields(input: &[u8]) -> Option<loom_compiler::Record> { json::read(input, 1 << 20, 32, true)?.as_record().cloned() }
fn text(fields: &loom_compiler::Record, key: &str) -> Option<String> { fields.get(key)?.as_str().map(str::to_owned) }
fn truth(fields: &loom_compiler::Record, key: &str) -> bool { fields.get(key).is_some_and(Value::is_truthy) }
fn decode_hex(text: &str) -> Option<Vec<u8>> { text.as_bytes().chunks(2).map(|pair| Some(((pair[0] as char).to_digit(16)? * 16 + (*pair.get(1)? as char).to_digit(16)?) as u8)).collect() }
fn trust(value: i64) -> Option<Trust> { match value { 0 => Some(Trust::Untrusted), 1 => Some(Trust::User), 2 => Some(Trust::App), _ => None } }
fn refused() -> LoomBridgeAnswer { LoomBridgeAnswer { id: 0, length: 0, state: REFUSED, reason: 0 } }
fn result(ok: bool) -> LoomBridgeAnswer { LoomBridgeAnswer { id: 0, length: 0, state: if ok { DONE } else { REFUSED }, reason: 0 } }

pub fn open(_: u64, input: &[u8]) -> LoomBridgeAnswer {
    let Some(fields) = fields(input) else { return refused() };
    let (Some(own), Some(abi), Some(trust), Some(key), Some(bundled_key)) = (text(&fields, "own"), text(&fields, "abi"), fields.get("trust").and_then(Value::as_int).and_then(trust), text(&fields, "key").and_then(|value| decode_hex(&value)), text(&fields, "bundledKey").and_then(|value| decode_hex(&value))) else { return refused() };
    let bundled = text(&fields, "bundled").map(PathBuf::from);
    keep(|_| 0, || Some(PreludeCache::new(own, bundled, CacheBuild { abi, trust, refuses_sensitive: truth(&fields, "sensitive") }, key, bundled_key)))
}

pub fn read(id: u64, input: &[u8]) -> LoomBridgeAnswer {
    let Some(fields) = fields(input) else { return bytes(|| None) };
    let Some(name) = text(&fields, "name") else { return bytes(|| None) };
    let kind = fields.get("kind").and_then(Value::as_int).unwrap_or(0);
    let mode = if fields.get("mode").and_then(Value::as_int).unwrap_or(0) == 0 { ReadMode::Header } else { ReadMode::Full };
    let stale = truth(&fields, "stale");
    with::<PreludeCache, _>(id, |cache| {
        let path = if kind == 0 { Some(cache.cache_path(&name)) } else { cache.index_path(&name, stale) };
        let Some(path) = path else { return bytes(|| None) };
        let result = cache.read(&path, mode);
        if matches!(result, CacheRead::Miss) && kind == 0 && mode == ReadMode::Full { cache.discard(&name); }
        bytes(|| PreludeCache::response_bytes(result))
    }).unwrap_or_else(|| bytes(|| None))
}

fn entry(fields: &loom_compiler::Record) -> Option<(String, String, BTreeMap<String, String>, CompiledEntry)> {
    let id = text(fields, "id")?;
    let key = text(fields, "key")?;
    let modules = fields.get("modules")?.as_record()?.iter().map(|(key, value)| Some((key.to_string(), value.as_str()?.to_owned()))).collect::<Option<BTreeMap<_, _>>>()?;
    let compiled = match text(fields, "kind")?.as_str() {
        "memory" => CompiledEntry::Memory(decode_hex(&text(fields, "body")?)?),
        "failure" => CompiledEntry::Failure { served_key: text(fields, "served").unwrap_or_default(), key: key.clone(), reason: text(fields, "reason")? },
        "served" => CompiledEntry::Served { served_key: text(fields, "served").unwrap_or_default(), key: key.clone() },
        _ => return None,
    };
    Some((id, key, modules, compiled))
}

pub fn write(id: u64, input: &[u8]) -> LoomBridgeAnswer {
    let Some(fields) = fields(input) else { return refused() };
    with::<PreludeCache, _>(id, |cache| {
        if text(&fields, "kind").as_deref() == Some("index") {
            let (Some(name), Some(prelude), Some(components), Some(items)) = (text(&fields, "name"), text(&fields, "prelude"), text(&fields, "components"), fields.get("entries").and_then(Value::as_record)) else { return false };
            let entries = items.iter().filter_map(|(id, value)| Some((id.to_string(), CompiledEntry::from_fields(value.as_list()?)?))).collect::<BTreeMap<_, _>>();
            let ineligible = fields.get("ineligible").and_then(Value::as_list).map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
            let table = LaunchTable { key: prelude, components, entries, ineligible };
            return cache.launch_index(&table).is_some_and(|record| cache.write(&cache.own_path(&name), &record));
        }
        let Some((id, key, modules, compiled)) = entry(&fields) else { return false };
        cache.record(compiled, &id, &key, modules).is_some_and(|record| cache.write(&cache.cache_path(&key), &record))
    }).map_or_else(|| refused(), result)
}

pub fn clean(id: u64, input: &[u8]) -> LoomBridgeAnswer {
    let Some(fields) = fields(input) else { return refused() };
    let list = |key: &str| fields.get(key).and_then(Value::as_list).map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect::<BTreeSet<_>>()).unwrap_or_default();
    let active = list("active");
    let older: Vec<BTreeSet<String>> = fields.get("older").and_then(Value::as_list).map(|items| items.iter().filter_map(Value::as_list).map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect()).collect()).unwrap_or_default();
    let recent: Vec<(String, BTreeSet<String>)> = fields.get("recent").and_then(Value::as_list).map(|items| items.iter().filter_map(Value::as_list).filter_map(|item| Some((item.first()?.as_str()?.to_owned(), item.get(1)?.as_list()?.iter().filter_map(Value::as_str).map(str::to_owned).collect()))).collect()).unwrap_or_default();
    with::<PreludeCache, _>(id, |cache| {
        if let Some(items) = fields.get("discard").and_then(Value::as_list) {
            for key in items.iter().filter_map(Value::as_str) { cache.discard(key); }
        }
        if fields.get("active").is_some() || fields.get("older").is_some() || fields.get("recent").is_some() { cache.clean(&active, &older, &recent, &cache.own_path(".")); }
        true
    }).map_or_else(|| refused(), result)
}
