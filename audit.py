"""Inventory the extracted upstream tree without executing it."""
from pathlib import Path
import hashlib, re, sys, csv, tomllib
root=Path(sys.argv[1])
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['path','bytes','sha256','Linux references','test attributes','dependencies'])
for p in sorted(root.rglob('*')):
    if not p.is_file(): continue
    b=p.read_bytes()
    deps=tomllib.loads(b.decode()).get('dependencies',{}) if p.name=='Cargo.toml' else {}
    out.writerow([p.relative_to(root).as_posix(),len(b),hashlib.sha256(b).hexdigest(),len(re.findall(rb'pengvin[_-]linux|libc::|std::os::(?:unix|linux)|/proc/|/sys/|__linux__',b)),b.count(b'#[test]'),' '.join(deps)])
