// SPDX-License-Identifier: MIT
use sunlight_elf::{gnu, DynamicImage, SegmentPlan};

fn main() {
    println!("SegmentPlan={} bytes", std::mem::size_of::<SegmentPlan>());
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).unwrap();
        let size = bytes.len();
        let mut plans = Vec::new();
        let mut emit = |p: &SegmentPlan| plans.push(*p);
        let role;
        let result = if path.ends_with("/static") {
            role = "static";
            let header = sunlight_elf::parse_elf_header(&bytes).unwrap();
            sunlight_elf::plan_segments(&bytes, &header, 4096, 1 << 32, &mut emit).unwrap();
            let image = DynamicImage::parse(&bytes).unwrap();
            let relro = image.relro(&plans, 0).unwrap().unwrap();
            println!("static RELRO {relro:x?}");
            assert!(relro.0 < relro.1);
            let mut denied = plans.clone();
            for plan in &mut denied {
                if plan.prot == sunlight_elf::SegmentProt::ReadWrite {
                    plan.prot = sunlight_elf::SegmentProt::Read;
                }
            }
            assert!(image.relro(&denied, 0).is_err());
            Ok(())
        } else {
            let (img, base) = if path.ends_with(gnu::SIBLING) {
                role = "ld";
                assert_eq!(size, gnu::SIZE);
                (
                    DynamicImage::parse_bundle_image(&bytes).unwrap(),
                    0x80000000,
                )
            } else {
                role = "GNU";
                (gnu::application(&bytes).unwrap(), 0x20000000)
            };
            img.plan(
                (
                    base,
                    base + if role == "ld" {
                        1 << 24
                    } else {
                        sunlight_elf::APPLICATION_WINDOW
                    },
                ),
                base,
                &mut emit,
            )
            .and_then(|_| img.program_headers(&plans))
            .and_then(|_| img.relro(&plans, base))
            .map(|_| ())
        };
        let mapped: usize = plans.iter().map(|p| p.page_count * 4096).sum();
        let span = plans.last().zip(plans.first()).map(|(last, first)| {
            last.vaddr_page_start - first.vaddr_page_start + last.page_count as u64 * 4096
        });
        println!("{path} role={role} size={size} cap_ok={} result={result:?} count={} mapped={mapped} span={span:?}",size<=96<<20,plans.len());
        assert!(plans.len() <= 8);
        assert!(plans.windows(2).all(
            |p| p[0].vaddr_page_start + p[0].page_count as u64 * 4096 <= p[1].vaddr_page_start
        ));
        result.unwrap();
    }
}
