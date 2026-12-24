# javaw-rs

A small `javaw.exe` for Minecraft launchers on 64-bit Windows. It does the job of Mojang's
`MinecraftJava.exe`:

- Asks NVIDIA and AMD laptops for the dedicated GPU.
- Needs no Visual C++ runtime, so it also runs Java 8.
- Opens Java 18 and newer from folders with any letters, like `C:\Users\Danilović`.
- Prints startup errors to stderr instead of showing a dialog.

## Usage

Set `MINECRAFT_JRE_LOCATION` to the Java folder (the one with `bin\jli.dll`) and pass the usual
`javaw` arguments:

```bat
set MINECRAFT_JRE_LOCATION=C:\java\jdk-21
javaw.exe -cp game.jar Main
```

If Java could not be started at all, the exit code is 86.

Pick the exe for the Java version. They differ only in the embedded manifest:

| File              | Java          | Paths            |
| ----------------- | ------------- | ---------------- |
| `javaw-utf8.exe`  | 18 and newer  | Any              |
| `javaw-ansi.exe`  | 9 to 17       | System code page |
| `javaw-java8.exe` | 8             | System code page |

Rename it to `javaw.exe` if other programs look for that name.

## Verify a download

```sh
sha256sum -c javaw-utf8.exe.sha256
gh attestation verify javaw-utf8.exe --repo skmedix/javaw-rs
```

The exes are not code signed yet.

## Build

Needs Rust and the MSVC build tools. Run in Git Bash:

```sh
scripts/package.sh
JAVA8=... JAVA17=... JAVA21=... tests/smoke.sh
```

To release, update the version in `Cargo.toml` and push a matching `v*` tag.

Not affiliated with Mojang, Microsoft or Oracle.
