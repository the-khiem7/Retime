//! `patterns` and `test-name`: look at the detection rules without touching files.

use crate::cli::{PatternsArgs, TestNameArgs};
use crate::common::{self, Code, Mode};
use crate::render::{candidates_json, emit, emit_json, kind_str, parsed_text, SCHEMA_VERSION};
use anyhow::Result;
use retime_core::detect::{detect, DetectContext};
use serde_json::json;
use std::path::Path;

pub fn patterns(mode: &Mode, args: &PatternsArgs) -> Result<Code> {
    let zone = common::parse_zone(&args.tz)?;
    let set = common::parse_patterns(&args.pattern)?;
    let ctx = DetectContext::default();
    let mut rows = Vec::new();
    for (i, p) in set.patterns().iter().enumerate() {
        let result = p.example.map(|ex| {
            let d = detect(&set, ex, &ctx);
            match (d.date(), d.reason()) {
                (Some(x), _) => parsed_text(&x, &zone),
                (None, Some(r)) => format!("NoMatch ({})", r.as_str()),
                (None, None) => String::new(),
            }
        });
        rows.push((i + 1, p, result));
    }
    if mode.json {
        let items: Vec<_> = rows
            .iter()
            .map(|(n, p, result)| {
                json!({
                    "order": n,
                    "id": p.id,
                    "label": p.label,
                    "kind": kind_str(p.kind),
                    "precision": p.kind.precision().label(),
                    "builtin": p.builtin,
                    "body": p.body,
                    "example": p.example,
                    "example_result": result,
                })
            })
            .collect();
        emit_json(&json!({
            "schema": SCHEMA_VERSION,
            "command": "patterns",
            "zone": zone.name(),
            "patterns": items,
        }));
        return Ok(Code::Success);
    }
    if !mode.quiet {
        emit(format!(
            "{:>2}  {:<20} {:<9} EXAMPLE -> RESULT ({})",
            "#",
            "ID",
            "KIND",
            zone.name()
        ));
    }
    for (n, p, result) in &rows {
        match (p.example, result) {
            (Some(ex), Some(r)) => emit(format!(
                "{n:>2}  {:<20} {:<9} {ex} -> {r}",
                p.id,
                kind_str(p.kind)
            )),
            _ => emit(format!(
                "{n:>2}  {:<20} {:<9} (custom) {}",
                p.id,
                kind_str(p.kind),
                p.body
            )),
        }
    }
    Ok(Code::Success)
}

pub fn test_name(mode: &Mode, args: &TestNameArgs) -> Result<Code> {
    let zone = common::parse_zone(&args.tz)?;
    let set = common::parse_patterns(&args.pattern)?;
    let ctx = DetectContext::default();
    let mut docs = Vec::new();
    for raw in &args.names {
        let name = Path::new(raw)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(raw.as_str());
        let det = detect(&set, name, &ctx);
        let result = match (det.date(), det.reason()) {
            (Some(x), _) => parsed_text(&x, &zone),
            (None, Some(r)) => format!("NoMatch ({})", r.as_str()),
            (None, None) => "-".to_string(),
        };
        if mode.json {
            docs.push(json!({
                "name": name,
                "result": if det.date().is_some() { "ok" } else { "NoMatch" },
                "date": det.date().map(|x| parsed_text(&x, &zone)),
                "reason": det.reason().map(|r| r.as_str()),
                "pattern": det.winner().map(|c| c.pattern_id.clone()),
                "precision": det.precision().map(|p| p.label()),
                "candidates": candidates_json(&det, &zone),
            }));
            continue;
        }
        if mode.quiet {
            emit(format!("{name}: {result}"));
            continue;
        }
        emit(name);
        let how = det
            .winner()
            .map(|c| format!(" ({}, {})", c.pattern_id, c.precision().label()))
            .unwrap_or_default();
        emit(format!("  result:     {result}{how}"));
        if det.candidates.is_empty() {
            emit("  candidates: none");
        } else {
            emit("  candidates:");
            for (i, c) in det.candidates.iter().enumerate() {
                let mark = if det.winner == Some(i) { "*" } else { " " };
                let out = match &c.outcome {
                    Ok(d) => parsed_text(d, &zone),
                    Err(r) => r.as_str().to_string(),
                };
                emit(format!(
                    "    {mark} {:<20} \"{}\" -> {out}",
                    c.pattern_id, c.matched
                ));
            }
        }
    }
    if mode.json {
        emit_json(&json!({
            "schema": SCHEMA_VERSION,
            "command": "test-name",
            "zone": zone.name(),
            "names": docs,
        }));
    }
    Ok(Code::Success)
}
