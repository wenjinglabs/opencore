"""Build the public Android modules and publish them to a local Maven directory."""
import argparse
import os
import subprocess
import sys
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
MODULES = ("opencore", "opencore-agent", "opencore-plugins", "opencore-compose",
           "opencore-controls", "openbridge-api", "openbridge")
ABIS = ("arm64-v8a", "x86_64")


def command(repository: Path, abi: str, offline: bool) -> list[str]:
    wrapper = ROOT / ("gradlew.bat" if os.name == "nt" else "gradlew")
    args = [str(wrapper), f"-Dmaven.repo.local={repository.resolve()}",
            f"-PopencorePython={sys.executable}", "--max-workers=3"]
    if offline:
        args.append("--offline")
    if abi == "x86_64":
        args.append("-PopencoreDevX64Only=true")
    args.extend([":opencore-agent:testDebugUnitTest", ":opencore-plugins:testDebugUnitTest"])
    args.extend(f":{name}:publishReleasePublicationToMavenLocal" for name in MODULES)
    return args


def verify(repository: Path, abi: str) -> None:
    for name in MODULES:
        stem = repository / "io/opencore" / name / "1.0.0" / f"{name}-1.0.0"
        archive = Path(f"{stem}.{'jar' if name == 'openbridge-api' else 'aar'}")
        for path in (archive, Path(f"{stem}.pom")):
            if not path.is_file() or not path.stat().st_size:
                raise FileNotFoundError(f"Missing local artifact {path}")
        with ZipFile(archive) as artifact:
            if name != "openbridge-api" and "classes.jar" not in artifact.namelist():
                raise ValueError(f"No classes in {archive}")
            if name == "opencore":
                engines = {item for item in artifact.namelist()
                           if item.startswith("jni/") and item.endswith("/libopencore.so")}
                if engines != {f"jni/{abi}/libopencore.so"}:
                    raise ValueError(f"Expected only {abi} in {archive}, got {sorted(engines)}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--abi", choices=ABIS, default=ABIS[0])
    parser.add_argument("--repository", type=Path, help="Use a different directory for each ABI.")
    parser.add_argument("--offline", action="store_true", help="Use cached Gradle and Cargo dependencies.")
    args = parser.parse_args()
    repo = (args.repository or ROOT / "build/host-maven" / args.abi).expanduser().resolve()
    env = os.environ.copy()
    if args.offline:
        env["CARGO_NET_OFFLINE"] = "true"
    subprocess.run(command(repo, args.abi, args.offline), cwd=ROOT, env=env, check=True)
    verify(repo, args.abi)
    print(f"Verified {len(MODULES)} modules for {args.abi}.")
    print(f'Host Gradle option: "-Dmaven.repo.local={repo}"')


if __name__ == "__main__":
    main()
