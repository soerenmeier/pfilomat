// the iron-os repository is expected next to this one
fn iron_os_buildroot() {
	"../../iron-os/buildroot"
}

fn build(arch, channel) {
	build(arch, channel, "Release");
}

fn build(arch, channel, hostChannel) {
	if arch != "Amd64" {
		panic("pfilomat is only built for Amd64");
	}
	let host = fs::full_path(
		iron_os_buildroot() + "/buildroot/output/intel/" + hostChannel + "/host"
	);
	// not riji's rust_build: gpui needs a newer rust than buildroot's
	let build = cmd(["bash", "build.sh", host, channel]);
	build.execute();
}

fn pack(dest, arch, channel) {
	fs::copy("../target/rust_build/pfilomat-device", dest);
}
