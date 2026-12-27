"""Prove that three suites per OS actually executed a single staged binary."""
import argparse, hashlib, json, os, re, shutil, struct
from pathlib import Path

def evidence(path, source, build, host):
    if not re.fullmatch(r"[0-9a-f]{40}",source) or not re.fullmatch(r"[1-9][0-9]*",build) or host not in {"Windows","Linux"}:
        raise ValueError("bad test identity")
    if path.is_symlink() or not path.is_file():raise ValueError("not a regular executable")
    d=path.read_bytes()
    if host=="Windows":
        if len(d)<256 or d[:2]!=b"MZ":raise ValueError("not PE")
        pe=struct.unpack_from("<I",d,60)[0]
        if not 64<=pe<=len(d)-26 or d[pe:pe+4]!=b"PE\0\0" or struct.unpack_from("<H",d,pe+4)[0]!=0x8664 or struct.unpack_from("<H",d,pe+24)[0]!=0x20b:raise ValueError("not AMD64 PE32+")
    elif not (len(d)>64 and d[:7]==b"\x7fELF\x02\x01\x01" and struct.unpack_from("<H",d,18)[0]==62):
        raise ValueError("not little-endian ELF x86_64")
    return {"source":source,"build":build,"host":host,"bytes":len(d),"sha256":hashlib.sha256(d).hexdigest()}

def operation(mode, staged, live, source, build, host):
    staged=Path(staged);live=Path(live);name="Atomic.exe" if host=="Windows" else "Atomic"
    if live.name!=name:raise ValueError("unexpected native file name")
    bin=staged/name;metadata=staged/"native-bytes.json"
    if mode=="stage":
        report=evidence(live,source,build,host)
        staged.mkdir(parents=True,exist_ok=False)
        shutil.copyfile(live,bin);metadata.write_text(json.dumps(report,sort_keys=True)+"\n",encoding="utf8")
    elif mode not in {"restore","verify"}:raise ValueError(mode)
    if sorted(p.name for p in staged.iterdir())!=sorted((name,metadata.name)):raise ValueError("staging tree differs")
    if metadata.is_symlink() or not metadata.is_file():raise ValueError("missing receipt")
    manifest=json.loads(metadata.read_text(encoding="utf8"))
    if manifest!=evidence(bin,source,build,host):raise ValueError("staging checksum/source mismatch")
    if mode=="restore":
        live.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(bin,live)
        if host=="Linux":os.chmod(live,0o755)
    if manifest!=evidence(live,source,build,host):raise ValueError("suite executable bytes differ")
    print(json.dumps({"operation":mode,**manifest},sort_keys=True));return manifest

def self_test():
    import tempfile
    data=bytearray(320);data[:7]=b"\x7fELF\x02\x01\x01";struct.pack_into("<H",data,18,62)
    with tempfile.TemporaryDirectory() as td:
        root=Path(td);live=root/"Atomic";stage=root/"stage";live.write_bytes(data)
        args=(stage,live,"b"*40,"2641707","Linux")
        r=operation("stage",*args);live.unlink();assert operation("restore",*args)==r
        assert operation("verify",*args)==r
        # Any changed byte / source / build / target machine must be rejected.
        def rejects(fn):
            try:fn()
            except ValueError:return
            raise AssertionError("mismatched staged binary accepted")
        live.write_bytes(data+b"-unexpected");rejects(lambda:operation("verify",*args))
        rejects(lambda:operation("restore",stage,live,"c"*40,"2641707","Linux"))
        rejects(lambda:operation("restore",stage,live,"b"*40,"2641708","Linux"))
        rejects(lambda:evidence(live,"b"*40,"2641707","Windows"))
        (stage/"extra").write_text("not part of game");rejects(lambda:operation("restore",*args))

if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("args",nargs="*");p.add_argument("--self-test",action="store_true")
    a=p.parse_args();self_test() if a.self_test else operation(*a.args)
