#!/usr/bin/perl
# Rustc wrapper for every worktree (.cargo/config.toml, build.rustc-wrapper).
# 1. Limits how many compiler runs the whole Mac does at once: a run takes one
#    of PP_BUILD_SLOTS lock files (default 4) before it starts and waits while
#    all are taken. Many threads building at the same time then queue instead
#    of driving the load to 200 on 8 cores. A lock is a flock on a file, so it
#    is freed when this wrapper ends, also when it crashes or is killed.
# 2. Hands the run to sccache, which caches the result across worktrees.
# Version queries of cargo (no --crate-name) skip the queue, and so does
# every run with PP_BUILD_PRIORITY=1 (the merge gate: it must not wait
# behind the builds of the threads that wait for it). While a merge gate runs
# (its lock folder pp-merge-gate.lock exists in the git folder), all other
# compiler runs wait, so the gate has the Mac to itself.
use strict;
use warnings;
use Fcntl qw(:flock);

my $sccache = '/opt/homebrew/bin/sccache';
# Hide cargo's jobserver from sccache: a sccache server started by this run
# would take over the jobserver of this one cargo and keep it after cargo
# ends. Lost tokens then left the shared server compiling one crate at a time
# for every worktree (seen 10.12.2026). Without it the server uses all cores.
delete @ENV{qw(CARGO_MAKEFLAGS MAKEFLAGS MFLAGS)} if -x $sccache;
my @cmd = -x $sccache ? ($sccache, @ARGV) : @ARGV;
# The sccache cache lives on the build volume when its disk is mounted (not
# in Time Machine, so no local snapshot holds it). Only a sccache server that
# starts takes this up; a running one keeps its folder until it idles out.
my $volume = $ENV{PP_BUILD_VOLUME} // '/Volumes/Ebbel Studio/software/parcel planet/build';
my ($disk) = $volume =~ m{^(/Volumes/[^/]+)};
if (!$ENV{SCCACHE_DIR} && (!$disk || -d $disk)) {
    $ENV{SCCACHE_DIR} = "$volume/sccache";
    $ENV{SCCACHE_CACHE_SIZE} //= '40G';
}

if (!$ENV{PP_BUILD_PRIORITY} && grep { $_ eq '--crate-name' } @ARGV) {
    my $slots = $ENV{PP_BUILD_SLOTS} || 4;
    my $dir = "$ENV{HOME}/Library/Caches/parcel-planet-build-slots";
    mkdir $dir unless -d $dir;
    # The lock stays in this process (close-on-exec, the default), so the
    # sccache server that a run may start does not inherit it.
    my $fh;
    my $gate = gate_lock();
    WAIT: while (1) {
        if ($gate && gate_running($gate) && !under_gate($gate)) {
            select(undef, undef, undef, 1);
            next;
        }
        for my $i (1 .. $slots) {
            open(my $f, '>>', "$dir/slot-$i") or die "rustc-wrapper: $dir/slot-$i: $!";
            if (flock($f, LOCK_EX | LOCK_NB)) {
                $fh = $f;
                last WAIT;
            }
            close $f;
        }
        select(undef, undef, undef, 0.2);
    }
    my $rc = system(@cmd);
    die "rustc-wrapper: cannot run $cmd[0]: $!" if $rc == -1;
    exit($rc & 127 ? 128 + ($rc & 127) : $rc >> 8);
}
exec @cmd or die "rustc-wrapper: cannot run $cmd[0]: $!";

# Whether a merge gate is running: its lock folder exists and the process
# named in it is alive (a lock left by a killed gate holds nobody up).
sub gate_running {
    my ($gate) = @_;
    return 0 unless -d $gate;
    open(my $f, '<', "$gate/pid") or return 1;
    my $gpid = <$f>;
    return 1 unless defined $gpid && $gpid =~ /(\d+)/;
    return kill(0, $1) ? 1 : 0;
}

# Whether this run belongs to the gate itself (the gate's pid, written in
# its lock folder, is one of our ancestors): then it must not wait for itself,
# also where the gate does not set PP_BUILD_PRIORITY.
sub under_gate {
    my ($gate) = @_;
    open(my $f, '<', "$gate/pid") or return 0;
    my $gpid = <$f>;
    return 0 unless defined $gpid && $gpid =~ /(\d+)/;
    $gpid = $1;
    my $pid = getppid();
    for (1 .. 30) {
        return 1 if $pid == $gpid;
        last if $pid <= 1;
        my $p = `ps -o ppid= -p $pid`;
        last unless $p =~ /(\d+)/;
        $pid = $1;
    }
    return 0;
}

# The lock folder of the merge gate, in the git folder shared by all worktrees.
sub gate_lock {
    use File::Basename qw(dirname);
    use Cwd qw(abs_path);
    my $root = dirname(dirname(abs_path(__FILE__)));
    my $git = "$root/.git";
    if (-f $git) {
        # a worktree: .git is a file "gitdir: <main>/.git/worktrees/<name>"
        open(my $f, '<', $git) or return;
        my $line = <$f>;
        return unless $line && $line =~ /^gitdir: (.*?)\s*$/;
        $git = dirname(dirname($1));
    }
    return "$git/pp-merge-gate.lock";
}
