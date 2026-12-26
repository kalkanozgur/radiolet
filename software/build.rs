//! Embeds the manifest and the exe's icon. The icon is drawn here and written as a `.res`
//! file, which the linker takes as it is: no resource compiler and no image file.
#[path = "src/icon.rs"]
#[allow(dead_code)]
mod icon;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

/// One entry of a `.res` file, with numbers for its type and name.
fn resource(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes()); // header size
    for n in [0xFFFF, kind, 0xFFFF, id] {
        res.extend(n.to_le_bytes());
    }
    res.extend([0; 16]); // versions, flags and language
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
}

fn icon_resources() -> Vec<u8> {
    // Every .res file starts with an empty entry.
    let mut res = Vec::new();
    resource(&mut res, 0, 0, &[]);
    let sizes = [16u32, 20, 24, 32, 48, 64];
    // The exe's own icon first; then the green antenna of the tray and the panel, under which
    // Windows lists the app (the Start menu, the media card).
    let antenna = icon::Style::State {
        color: [30, 160, 90],
        inner: 255,
        outer: 255,
        cross: false,
    };
    let mut id = 0;
    for (number, style) in [(1, icon::Style::Badge), (2, antenna)] {
        let mut group = [0u16, 1, sizes.len() as u16].map(u16::to_le_bytes).concat();
        for size in sizes {
            id += 1;
            let pixels = icon::draw(size as usize, style);
            // A BITMAPINFOHEADER of double height, rows from the bottom up, then an empty mask.
            let mut image = Vec::new();
            for n in [40, size, size * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                image.extend(n.to_le_bytes());
            }
            for row in pixels.chunks(size as usize * 4).rev() {
                image.extend(row);
            }
            image.resize(image.len() + (size.div_ceil(32) * 4 * size) as usize, 0);
            resource(&mut res, RT_ICON, id, &image);
            group.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
            group.extend((image.len() as u32).to_le_bytes());
            group.extend(u16::to_le_bytes(id));
        }
        resource(&mut res, RT_GROUP_ICON, number, &group);
    }
    res
}

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=src/icon.rs");
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    let res = format!("{out}\\icon.res");
    std::fs::write(&res, icon_resources()).unwrap();
    println!("cargo:rustc-link-arg-bins={res}");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\app.manifest");
}
