//! Embeds Burrow's icon in the Windows program. Every other target gets nothing.

fn main() -> Result<(), embed_resource::CompilationResult> {
    println!("cargo::rerun-if-changed=windows/burrow.rc");
    println!("cargo::rerun-if-changed=windows/burrow.ico");
    // Does nothing unless the target is Windows. Fails when the resource compiler is missing, rather than building a
    // program with no icon.
    embed_resource::compile("windows/burrow.rc", embed_resource::NONE).manifest_required()
}
