#!/usr/bin/perl
# Rustc wrapper for every worktree (.cargo/config.toml, build.rustc-wrapper).
# 1. Limits how many compiler runs the whole Mac does at once: a run takes one
#    of PP_BUILD_SLOTS lock files (default 4) before it starts and waits while
#    all are taken. Many threads building at the same time then queue instead
#    of driving the load to 200 on 8 cores. A lock is a flock on a file, so it
#    is freed when this wrapper ends, also when it crashes or is killed.
# 2. Hands the run to sccache, which caches the result across worktrees.
# Version queries of cargo (no --crate-name) skip the queue.
use strict;
use warnings;
use Fcntl qw(:flock);

my $sccache = '/opt/homebrew/bin/sccache';
my @cmd = -x $sccache ? ($sccache, @ARGV) : @ARGV;

if (grep { $_ eq '--crate-name' } @ARGV) {
    my $slots = $ENV{PP_BUILD_SLOTS} || 4;
    my $dir = "$ENV{HOME}/Library/Caches/parcel-planet-build-slots";
    mkdir $dir unless -d $dir;
    # The lock stays in this process (close-on-exec, the default), so the
    # sccache server that a run may start does not inherit it.
    my $fh;
    WAIT: while (1) {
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
