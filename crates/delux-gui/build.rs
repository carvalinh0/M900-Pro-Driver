//! Embeds the icon in the Windows executable, which is what Explorer and the
//! taskbar show for the file itself. Other targets have no such resource.

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        embed_resource::compile("app.rc", embed_resource::NONE)
            .manifest_required()
            .expect("embedding the Windows icon");
    }
}
