//! Edge-case large-list performance benchmarks for Blurb (200 / 1,000 / 5,000 / 10,000 items).
//!
//! Run with: `cargo test --release perf_tests -- --nocapture`

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use rune::{Env, Pixels, Runtime, WheelEvent};

use crate::imaging::synthetic_demo_screen;
use crate::model::{CaptureItem, StoreData, unix_now};
use crate::ui::actions::InboxState;
use crate::ui::drawer::{FilterTab, drawer_view};

fn make_large_store(count: usize) -> StoreData {
    let now = unix_now();
    let mut store = StoreData {
        next_id: count as u64 + 1,
        onboarding_done: true,
        ..Default::default()
    };
    store.items = (0..count)
        .map(|i| {
            let id = (count - i) as u64;
            let has_img = i % 3 != 2;
            let has_agent = i % 4 == 0;
            CaptureItem {
                id,
                blurb: format!(
                    "Verify corridor telemetry alert #{id} near milepost {} before release #rail #ops #triage",
                    100 + (i % 900)
                ),
                is_todo: true,
                done: i % 10 == 9,
                tags: vec!["rail".into(), "ops".into(), "triage".into()],
                created_unix: now.saturating_sub((i as u64) * 90),
                source_app: Some(if has_img { "Chrome".into() } else { "HUD".into() }),
                image_path: has_img.then(|| format!("/tmp/blurb-bench-{id}.png")),
                raw_image_path: has_img.then(|| format!("/tmp/blurb-bench-{id}-raw.png")),
                image_width: if has_img { 1440 } else { 0 },
                image_height: if has_img { 900 } else { 0 },
                annotations: Vec::new(),
                agent_notes: has_agent.then(|| {
                    format!(
                        "Agent cross-checked capture #{id}: signal jitter matched relay handoff window."
                    )
                }),
            }
        })
        .collect();
    store
}

fn bench_list_size(count: usize) {
    let store = make_large_store(count);

    // 1. JSON serialization / deserialization roundtrip cost
    let t_ser = Instant::now();
    let json_val = store.to_json();
    let pretty = rune_json::to_string_pretty(&json_val).expect("serialize pretty");
    let ser_ms = t_ser.elapsed().as_secs_f64() * 1000.0;

    let t_de = Instant::now();
    let parsed = rune_json::parse_owned(&pretty).expect("parse");
    let loaded = StoreData::from_json(&parsed);
    let de_ms = t_de.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(loaded.items.len(), count);

    // 2. UI runtime benchmark (720×540 @ 2× Retina)
    let mut state = InboxState::from_store(store, Arc::new(OnceLock::new()));
    state.filter = FilterTab::Open;
    // Populate a shared thumbnail for the first 30 items (realistic visible set)
    let demo = synthetic_demo_screen(160, 112);
    let shared_px = Pixels::new();
    shared_px.set(demo.width, demo.height, demo.data);
    for item in state.store.items.iter().take(30) {
        if item.has_image() {
            state.thumbs.insert(item.id, shared_px.clone());
        }
    }

    let mut rt = Runtime::new(
        state,
        |s, _cx| drawer_view(s, 0.0),
        (720.0, 540.0),
        Env::new(true, 2.0),
    );

    let t_first = Instant::now();
    rt.frame(0.0);
    let first_ms = t_first.elapsed().as_secs_f64() * 1000.0;
    let first_els = rt.elements().len();

    // 3. Typing / interactive state mutation frame (5 iterations averaged)
    let mut mut_total = 0.0;
    for step in 1..=5 {
        rt.update(|s, _| s.quick_add.text.push('a'));
        let t = Instant::now();
        rt.frame(step as f64 * 0.016);
        mut_total += t.elapsed().as_secs_f64() * 1000.0;
    }
    let mut_avg_ms = mut_total / 5.0;

    // 4. Scroll frames (10 wheel ticks averaged)
    let mut scroll_total = 0.0;
    for step in 0..10 {
        let _ = rt.wheel_event(WheelEvent::new(0.0, -180.0).at(360.0, 320.0));
        let t = Instant::now();
        rt.frame(0.2 + step as f64 * 0.016);
        scroll_total += t.elapsed().as_secs_f64() * 1000.0;
    }
    let scroll_avg_ms = scroll_total / 10.0;
    let after_scroll_els = rt.elements().len();

    // 5. Filter switch (Open -> Snaps)
    rt.update(|s, _| s.set_filter(FilterTab::Snaps));
    let t_tab = Instant::now();
    rt.frame(0.5);
    let tab_ms = t_tab.elapsed().as_secs_f64() * 1000.0;

    assert!(
        first_els < 500,
        "virtualized inbox should mount O(viewport) elements, got {first_els} for n={count}"
    );
    assert!(
        after_scroll_els < 600,
        "virtualized inbox should stay bounded while scrolling, got {after_scroll_els} for n={count}"
    );

    eprintln!(
        "[PERF n={count:>5}] json_ser={ser_ms:>6.2}ms ({:>5} KB) | json_de={de_ms:>6.2}ms | \
         ui_first={first_ms:>7.2}ms (els={first_els:>6}) | ui_type_avg={mut_avg_ms:>6.2}ms | \
         ui_scroll_avg={scroll_avg_ms:>6.2}ms (els={after_scroll_els:>6}) | tab_switch={tab_ms:>6.2}ms",
        pretty.len() / 1024
    );
}

#[test]
fn bench_large_lists() {
    for &n in &[200, 1_000, 5_000, 10_000] {
        bench_list_size(n);
    }
}

#[test]
fn thumbnail_cache_evicts_and_stays_bounded_for_large_lists() {
    let store = make_large_store(500);
    let mut state = InboxState::from_store(store, Arc::new(OnceLock::new()));
    let demo = synthetic_demo_screen(32, 24);
    let px = Pixels::new();
    px.set(demo.width, demo.height, demo.data);
    for item in &state.store.items {
        state.thumbs.insert(item.id, px.clone());
    }
    assert_eq!(state.thumbs.len(), 500);
    state.on_inbox_visible_rows(200..215);
    assert!(
        state.thumbs.len() <= 160,
        "thumbnail cache should stay bounded, got {}",
        state.thumbs.len()
    );
}
