# The two lines a tmux configuration shows of the service (programs.daneel.bar.counts and .hosts), in the colours of `palette`: what the
# service pushes, and what stands there while it does not run. bar.nix takes them with the palette of the bar it makes; the options are
# those of the settings' theme.name.
{ palette }:
{
  counts = "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{DANEEL_COUNTS},#[fg=${palette.slot}]#[bg=${palette.status}]#[fg=${palette.dim}]#[bg=${palette.slot}]daneel ?#[fg=${palette.slot}]#[bg=${palette.status}]     #[default]}";
  hosts = "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{E:DANEEL_HOSTS}#{?#{m/r:␞#{client_pid}␟,#{DANEEL_TOAST}},#[range=user|toast]  #{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}#[norange],},#[fg=${palette.dim}]daneel is not running#[default]}#[align=right]#[fg=${palette.dim}]#{DANEEL_SELF}#{?#{==:#{DANEEL_CLOCK},0},,  %H:%M} ";
}
