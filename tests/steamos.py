"""Run the shipped desktop entry against an isolated home and scripted KDE choices."""
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile

with tempfile.TemporaryDirectory() as root:
    home = Path(root) / "Test Player"
    home.mkdir()
    entry = home / "Buddy Installer.desktop"
    shutil.copyfile(sys.argv[1], entry)
    zenity = home / "zenity"
    zenity.write_text("#!/bin/sh\ncase \"$*\" in *--radiolist*) echo disabled ;; *) echo desktop ;; esac\n")
    zenity.chmod(0o755)
    dialog = home / "kdialog"
    dialog.write_text("""#!/bin/sh
case "$*" in
    *--checklist*) echo desktop ;;
    *--msgbox*) ;;
    *) exit 99 ;;
esac
""")
    dialog.chmod(0o755)
    with entry.open() as stream:
        cmd = shlex.split(next(line[5:] for line in stream if line.startswith('Exec=')))
    assert cmd.pop() == '%k'
    env = dict(HOME=str(home), PATH=f"{home}:{os.environ['PATH']}")
    if sys.platform != "linux" or os.getenv("BUDDY_TEST_SKIP_SERVICE"):
        env["BUDDY_DATA_DIR"] = str(home / ".local/share/buddy/platform-v1")
    setup = subprocess.run([*cmd, entry.as_uri()], env=env, check=True, stdout=subprocess.PIPE)
    assert b"Networking setup failed" not in setup.stdout, setup.stdout
    buddy = home / 'Applications/buddy/ravenswatch-buddy'
    assert buddy.is_file()
    if sys.platform == 'linux':
        exe = home / 'SD Card/Ravenswatch.exe'
        exe.parent.mkdir()
        exe.write_bytes(b'unknown build')
        env['RW_BUDDY_HOME'] = str(home / 'isolated')
        run = subprocess.run([buddy, 'play', '--', '/bin/sh', '-c',
                              'test "$1" = "two words" && exit 37', 'test', 'two words', exe],
                             env=env, capture_output=True, timeout=10)
        assert run.returncode == 37, run.stderr
        assert b'Unverified Ravenswatch layout' in run.stderr, run.stderr
        assert b'Live features paused' in run.stderr, run.stderr
        assert b'History and builds remain available' in run.stderr, run.stderr
        assert (home / 'isolated/config/bridge-compatibility').read_bytes() == b'unsupported'
        assert not list(home.rglob('*.jsonl*'))
        assert exe.read_bytes() == b'unknown build'
    entry.write_bytes(entry.read_bytes()[:-3076])
    assert subprocess.run([*cmd, entry], env=env).returncode != 0
