"""The `mkconvert` command, compiled into the package."""

import signal
import sys

from mkconvert._mkconvert import cli_main


def main() -> None:
    """Run the command line with `sys.argv` and exit with its exit code."""
    # Rust runs without the GIL, so Python's own Ctrl-C handler would only run once it is done.
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    sys.exit(cli_main(["mkconvert", *sys.argv[1:]]))
