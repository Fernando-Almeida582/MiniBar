fn main() {
    println!("cargo:rerun-if-changed=assets/minibar.rc");
    println!("cargo:rerun-if-changed=assets/MiniBar.ico");
    embed_resource::compile("assets/minibar.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
