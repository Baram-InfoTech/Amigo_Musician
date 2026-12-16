use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = "android/assets/about/catalog.json";
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-env-changed=AMIGO_SUPPORT_EMAIL");
    let mut catalog: serde_json::Value =
        serde_json::from_slice(&fs::read(source).expect("reading app catalog"))
            .expect("app catalog");
    if let Ok(email) = env::var("AMIGO_SUPPORT_EMAIL")
        && !email.is_empty()
    {
        catalog["developer"]["contact_email"] = email.into();
    }
    fs::write(out.join("catalog.json"), catalog.to_string()).expect("writing app catalog");

    let apps = [
        "amigo-musician",
        "amigo-instrument",
        "amigo-player",
        "amigo-mcp",
    ];
    println!("cargo:rerun-if-changed=packaging/windows/amigo-version-info.rcinc");
    for app in apps {
        println!("cargo:rerun-if-changed=packaging/windows/{app}.rc");
        if app != "amigo-mcp" {
            println!("cargo:rerun-if-changed=packaging/windows/{app}.ico");
        }
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let tuple = ["MAJOR", "MINOR", "PATCH"]
        .map(|part| env::var(format!("CARGO_PKG_VERSION_{part}")).unwrap())
        .join(",");
    fs::write(
        out.join("amigo-version.h"),
        format!(
            "#define AMIGO_VERSION_TUPLE {tuple},0\n#define AMIGO_VERSION_STRING \"{version}\"\n"
        ),
    )
    .expect("writing Windows version header");

    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let windres = env::var("WINDRES").unwrap_or_else(|_| {
        if cfg!(windows) {
            "windres".into()
        } else {
            let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
            let arch = if arch == "x86" { "i686" } else { &arch };
            format!("{arch}-w64-mingw32-windres")
        }
    });

    for app in apps {
        let script = format!("{app}.rc");
        let resource = out.join(format!("{app}.{}", if msvc { "res" } else { "o" }));
        let mut rc = Command::new(if msvc { "rc.exe" } else { &windres });
        if msvc {
            rc.arg("/nologo")
                .arg("/i")
                .arg(&out)
                .arg("/fo")
                .arg(&resource)
                .arg(script);
        } else {
            rc.arg("-I")
                .arg(&out)
                .args(["-O", "coff"])
                .arg(script)
                .arg(&resource);
        }
        let result = rc
            .current_dir("packaging/windows")
            .status()
            .expect("could not run Windows resource compiler");
        assert!(result.success(), "compiling {app} resources failed");
        println!("cargo:rustc-link-arg-bin={app}={}", resource.display());
    }
}
