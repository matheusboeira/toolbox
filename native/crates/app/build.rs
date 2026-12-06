const ICONS_FOLDER: &str = "../../../src-tauri/icons";

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed={ICONS_FOLDER}/icon.ico");
    embed_resource::compile("app.rc", embed_resource::ParamsIncludeDirs(&[ICONS_FOLDER]))
        .manifest_optional()
        .expect("the icon resource compiles");
}
