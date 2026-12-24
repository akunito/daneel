# The two lines a tmux configuration shows of the service (programs.daneel.bar.counts and .hosts), in the colours of `palette`: what the
# service pushes, and what stands there while it does not run. bar.nix takes them with the palette of the bar it makes; the options are
# those of the settings' theme.name.
# `beside`: cells the line takes before the chips (the bar's counts), which a toast's cut counts too; `marks`: before this machine's name.
{ palette, beside ? "0", marks ? "" }:
let
  width = if beside == "0" then "#{client_width}" else "#{e|-|:#{client_width},${beside}}";
in
rec {
  counts = "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{DANEEL_COUNTS},#[fg=${palette.slot}]#[bg=${palette.status}]#[fg=${palette.dim}]#[bg=${palette.slot}]daneel ?#[fg=${palette.slot}]#[bg=${palette.status}]     #[default]}";
  # beside a toast the chips are cut to leave it room (bar.rs HOSTS, the same line; Panel release check F1). `body`: what stands left, alone,
  # for the bar to measure.
  body = "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{?#{m/r:␞#{client_pid}␟,#{DANEEL_TOAST}},#{?#{e|>|:#{w:#{E:DANEEL_HOSTS}},#{e|+|:#{e|-|:${width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}},4}}},1}},#{=/#{?#{e|<|:#{e|-|:${width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}},4}}},1},1,#{e|-|:${width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}},4}}}}/…:#{E:DANEEL_HOSTS}},#{E:DANEEL_HOSTS}}#[norange]#[default]#[range=user|toast]  #{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}#[norange],#{E:DANEEL_HOSTS}},#[fg=${palette.dim}]daneel is not running#[default]}";
  right = "#[align=right]${marks}#[fg=${palette.dim}]#{DANEEL_SELF}#{?#{==:#{DANEEL_CLOCK},0},,  %H:%M} ";
  hosts = body + right;
}
