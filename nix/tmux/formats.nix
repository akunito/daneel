# The two lines a tmux configuration shows of the service (programs.daneel.bar.counts and .hosts), in the colours of `palette`: what the
# service pushes, and what stands there while it does not run. bar.nix takes them with the palette of the bar it makes; the options are
# those of the settings' theme.name.
{ palette }:
{
  counts = "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{DANEEL_COUNTS},#[fg=${palette.slot}]#[bg=${palette.status}]#[fg=${palette.dim}]#[bg=${palette.slot}]daneel ?#[fg=${palette.slot}]#[bg=${palette.status}]     #[default]}";
  # beside a toast the chips are cut to leave it room (bar.rs HOSTS, the same line; Panel release check F1)
  hosts = "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{?#{m/r:␞#{client_pid}␟,#{DANEEL_TOAST}},#{?#{e|>|:#{w:#{E:DANEEL_HOSTS}},#{e|+|:#{e|-|:#{client_width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}},4}}},1}},#{=/#{?#{e|<|:#{e|-|:#{client_width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}},4}}},1},1,#{e|-|:#{client_width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}},4}}}}/…:#{E:DANEEL_HOSTS}},#{E:DANEEL_HOSTS}}#[norange]#[default]#[range=user|toast]  #{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}#[norange],#{E:DANEEL_HOSTS}},#[fg=${palette.dim}]daneel is not running#[default]}#[align=right]#[fg=${palette.dim}]#{DANEEL_SELF}#{?#{==:#{DANEEL_CLOCK},0},,  %H:%M} ";
}
