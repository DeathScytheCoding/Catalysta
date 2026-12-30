"""Conservative classifier for a complete PR diff. Print 'docs' or 'full'."""
import fnmatch
import json
import re
import subprocess
import sys


def classify(base, head, patterns_json):
    try:
        patterns = json.loads(patterns_json)
        if not isinstance(patterns, list) or not patterns or not all(
            isinstance(p, str) and p.endswith('.md') and not p.startswith(('/', '.github/', 'scripts/'))
            and '..' not in p.split('/') for p in patterns
        ):
            return 'full'
        if not all(re.fullmatch(r'[0-9a-f]{40}', ref) for ref in (base, head)):
            return 'full'
        # Disable rename detection so both paths of a rename are considered. NUL
        # separation handles spaces/newlines; no shell interpolation of pathnames.
        raw = subprocess.check_output(
            ['git', 'diff', '--raw', '--no-renames', '-z', base + '...' + head, '--'],
            stderr=subprocess.DEVNULL,
        )
        entries = raw.decode('utf-8').removesuffix('\0').split('\0')
        if len(entries) % 2 or not raw.endswith(b'\0'):
            return 'full'
        for metadata, path in zip(entries[::2], entries[1::2]):
            # A type or mode change can turn an allowlisted path into a runtime input.
            if not re.fullmatch(r':(?:000000|100644) (?:000000|100644) [0-9a-f]+ [0-9a-f]+ [AMD]', metadata):
                return 'full'
            if not (path.endswith('.md') and not path.startswith(('.github/', 'scripts/'))
                    and any(fnmatch.fnmatchcase(path, p) for p in patterns)):
                return 'full'
        return 'docs'
    except (OSError, ValueError, subprocess.CalledProcessError):
        pass
    return 'full'


if __name__ == '__main__':
    print(classify(*sys.argv[1:]) if len(sys.argv) == 4 else 'full')
