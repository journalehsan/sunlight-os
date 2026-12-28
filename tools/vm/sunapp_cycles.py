"""Repeat a Git SunApp lifecycle over a verified disposable DevVM interactive PTY."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

import pexpect


def sample(serial):
    with serial.open('rb') as stream:
        stream.seek(max(0, serial.stat().st_size - 65536))
        data = stream.read().decode(errors='replace')
    result = {}
    for kind in ('MEM', 'RESOURCES'):
        lines = re.findall(r'\[DEV-' + kind + r'\] (.*)', data)
        result[kind] = {k: int(v) for k, v in re.findall(r'(\w+)=(\d+)', lines[-1])}
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('generation', type=int)
    parser.add_argument('old', type=Path, help='extracted qualified bundle')
    parser.add_argument('new', type=Path, help='extracted signed candidate bundle')
    parser.add_argument('--cycles', type=int, default=20)
    parser.add_argument('--project', default='Documents/remove101')
    parser.add_argument('--name', default='Preserved')
    args = parser.parse_args()
    root = Path(os.environ['SUNLIGHT_VM_DIR']).resolve()
    tool = Path(__file__).with_name('dev.sh').resolve()
    if root == tool.parents[2] / 'vm' or not re.fullmatch(r'[\w./-]+', args.project):
        parser.error('specify a disposable VM and a project path without shell syntax')
    ids = json.loads(subprocess.check_output([tool, 'version']))
    if (ids['generation'] != args.generation or not ids['running'] or
            ids['running'] != ids['installed'] or ids['running'] != ids['expected']):
        parser.error('guest identity mismatch')
    serial = root / 'dev/serial.log'
    references = []
    for path in (args.old, args.new):
        program = path / 'Program/git'
        references.append(dict(
            version=subprocess.check_output([program, '--version'], text=True).strip(),
            blob=subprocess.check_output(['git', 'hash-object', program], text=True).strip(),
            sha256=hashlib.sha256(program.read_bytes()).hexdigest()))
    if references[0]['version'] == references[1]['version']:
        parser.error('distinct releases required')
    print(json.dumps(dict(build=ids['running']['id'], references=references)), flush=True)
    def connect():
        return pexpect.spawn('ssh', ['-F', str(root / 'ssh/config'), '-oBatchMode=yes', 'sunlight-dev'],
                             dimensions=(30, 140), encoding='utf8', timeout=200)

    def retire():
        child.sendline('exit')
        child.expect(pexpect.EOF)
        child.close()
        if child.exitstatus != 0:
            raise RuntimeError('SSH exit status mismatch')

    child = connect()
    opened = time.monotonic()
    prompt = 'user@sunlight:~$ '
    git = '/home/user/Applications/Git-Repository.sunapp/Program/git'

    def command(line, expected):
        child.sendline(line)
        child.expect_exact(prompt)
        if expected not in child.before or 'app_done' not in child.before:
            raise RuntimeError(child.before)
        return child.before

    def check(ref):
        command(git + ' --version', ref['version'])
        command(git + ' hash-object ' + git, ref['blob'])
        command(git + ' -C ' + args.project + ' config user.name', '\x07' + args.name + '\r')

    try:
        child.expect_exact(prompt)
        check(references[0])
        for cycle in range(1, args.cycles + 1):
            # Session Manager retires an SSH shell after 30 minutes even
            # during foreground work. Reauthenticate between complete pairs.
            if time.monotonic() - opened > 20 * 60:
                retire()
                child = connect()
                opened = time.monotonic()
                child.expect_exact(prompt)
                check(references[0])
            for op, ref in [('update', references[1]), ('rollback', references[0])]:
                offset = serial.stat().st_size
                started = time.monotonic()
                response = command('sunpkg ' + op + ' org.sunlight.helios.git --user',
                                   'Published org.sunlight.helios.git ')
                elapsed = round(1000 * (time.monotonic() - started))
                check(ref)
                time.sleep(1.3)
                with serial.open('rb') as stream:
                    stream.seek(offset)
                    log = stream.read().decode(errors='replace')
                pids = re.findall(r"process_mark_finished pid=(\d+) name='sunpkg' reason=exit code=0", log)
                if len(pids) != 1 or not re.search(
                        rf"process_reaped pid={pids[0]} name='sunpkg'.*ipc_cleared=0", log):
                    raise RuntimeError('missing or ambiguous transaction retirement')
                print(json.dumps(dict(cycle=cycle, op=op, pid=int(pids[0]), elapsed_ms=elapsed,
                                      report=response, verified=ref['blob'], **sample(serial))), flush=True)
        retire()
    finally:
        child.close()


if __name__ == '__main__':
    main()
