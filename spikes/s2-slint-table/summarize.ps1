param([string]$Dir = "$PSScriptRoot\bench-out\run")
foreach ($f in Get-ChildItem $Dir -Filter 'bench-*.json') {
  $j = Get-Content $f.FullName -Raw | ConvertFrom-Json
  "=== $($j.renderer) / $($j.table)"
  "startup: show=$([math]::Round($j.startup.show_returned_ms,1)) tick=$([math]::Round($j.startup.event_loop_first_tick_ms,1)) first_frame=$($j.startup.first_frame_ms)"
  "mem idle ws/priv: $($j.mem_idle.working_set_mb)/$($j.mem_idle.private_mb)  loaded: $($j.mem_loaded.working_set_mb)/$($j.mem_loaded.private_mb)  after ops: $($j.mem_after_ops.working_set_mb)/$($j.mem_after_ops.private_mb) end: $($j.mem_end.working_set_mb)/$($j.mem_end.private_mb)"
  "load gen+view ms: $([math]::Round($j.load.generate_and_view_ms,1))  first snapshot: $([math]::Round($j.snapshot_ms_loaded_first,1))"
  "snapshot while scrolling (ms): mean=$($j.snapshot_scroll_ms.mean) p50=$($j.snapshot_scroll_ms.p50) p95=$($j.snapshot_scroll_ms.p95) max=$($j.snapshot_scroll_ms.max)"
  $s = $j.scroll_frames
  if ($s.frames) { "scroll frames: fps=$($s.fps) interval p50/p95/max=$($s.frame_interval_ms.p50)/$($s.frame_interval_ms.p95)/$($s.frame_interval_ms.max) render cpu mean/p50/p95/p99/max=$($s.render_cpu_ms.mean)/$($s.render_cpu_ms.p50)/$($s.render_cpu_ms.p95)/$($s.render_cpu_ms.p99)/$($s.render_cpu_ms.max)" } else { "scroll frames: $($s.note)" }
  $o = $j.ops
  "sort model ms mean/max=$($o.sort.model_ms.mean)/$($o.sort.model_ms.max)  next frame (snapshot) mean/max=$($o.sort.first_frame_after_ms.mean)/$($o.sort.first_frame_after_ms.max)"
  "filter model ms mean/max=$($o.filter.model_ms.mean)/$($o.filter.model_ms.max)  next frame mean/max=$($o.filter.first_frame_after_ms.mean)/$($o.filter.first_frame_after_ms.max)"
  "select all model/snap: $([math]::Round($o.select_all.model_ms,2))/$([math]::Round($o.select_all.snapshot_ms,1)) none: $([math]::Round($o.select_none.model_ms,2))"
  foreach ($x in $j.jobs) { "job $($x.feed) n=$($x.rows) wall=$($x.wall_ms) rows/s=$($x.rows_per_s) calls=$($x.ui_callbacks) cb_total=$($x.callback_total_ms) cb_max=$($x.callback_max_ms) late p50/p95/p99/max=$($x.ui_lateness_ms_10ms_timer.p50)/$($x.ui_lateness_ms_10ms_timer.p95)/$($x.ui_lateness_ms_10ms_timer.p99)/$($x.ui_lateness_ms_10ms_timer.max) fps=$($x.frames.fps) render p95/max=$($x.frames.render_cpu_ms.p95)/$($x.frames.render_cpu_ms.max) interval p95/max=$($x.frames.frame_interval_ms.p95)/$($x.frames.frame_interval_ms.max) midfilter=$($x.mid_job_filter.filter_model_ms)/$($x.mid_job_filter.filter_snapshot_ms)" }
  "cancel: $($j.cancel.cancel_to_finished_ms) ms at $($j.cancel.rows_done_at_cancel)"
}

