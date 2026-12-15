//! Integration tests for Alpha 3 `PNG v4` ternary `±1` STC and opt-in Dual-Ribbon decoy vaults.

use std::time::{SystemTime, UNIX_EPOCH};

use png::{BitDepth, ColorType, Encoder};
use ribbon_core::error::RibbonError;
use ribbon_core::format::EmbeddingMode;
use ribbon_core::format::vault::{RibbonVault, VaultEntry};
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, extract_vault_from_memory, hide_dual_png_in_memory,
    hide_vault_in_memory,
};

fn make_textured_rgb_png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = Encoder::new(&mut out, w, h);
    enc.set_color(ColorType::Rgb);
    enc.set_depth(BitDepth::Eight);
    let mut data = vec![0u8; (w as usize) * (h as usize) * 3];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let idx = (y * w as usize + x) * 3;
            data[idx] = ((x * 17 + y * 31) % 251) as u8;
            data[idx + 1] = ((x * 23 + y * 13) % 241) as u8;
            data[idx + 2] = ((x * 11 + y * 43) % 233) as u8;
        }
    }
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&data).unwrap();
    drop(writer);
    out
}

#[test]
fn single_vault_png_v4_ternary_roundtrip_succeeds() {
    let cover = make_textured_rgb_png(220, 220);
    let vault = RibbonVault {
        entries: vec![
            VaultEntry::from_bytes("alpha.txt", b"PNG v4 ternary keepsake alpha!".to_vec(), 0)
                .unwrap(),
            VaultEntry::from_bytes("beta.bin", vec![0x11, 0x22, 0x33, 0x44, 0x55], 0).unwrap(),
        ],
    };
    let mut opts = HideOptions::default();
    opts.embedding_mode = EmbeddingMode::PngV4TernaryStc;
    opts.oxipng_preset = 0;

    let packed = hide_vault_in_memory(&cover, &vault, b"ternary-pass-1", &opts).unwrap();
    assert_eq!(packed.embedding_mode, EmbeddingMode::PngV4TernaryStc);

    let extracted =
        extract_vault_from_memory(&packed.stego_bytes, b"ternary-pass-1", &ExtractOptions::default())
            .unwrap();
    assert_eq!(extracted.embedding_mode, EmbeddingMode::PngV4TernaryStc);
    assert_eq!(extracted.vault.entries.len(), 2);
    assert_eq!(
        extracted.vault.entries[0].data.as_slice(),
        b"PNG v4 ternary keepsake alpha!"
    );
    assert_eq!(
        extracted.vault.entries[1].data.as_slice(),
        &[0x11, 0x22, 0x33, 0x44, 0x55]
    );
}

#[test]
fn dual_ribbon_vault_cross_unlocks_independently_without_corruption() {
    let cover = make_textured_rgb_png(280, 280);
    let decoy = RibbonVault {
        entries: vec![
            VaultEntry::from_bytes("recipe.txt", b"Strawberry shortcake decoy recipe.".to_vec(), 0)
                .unwrap(),
        ],
    };
    let hidden = RibbonVault {
        entries: vec![
            VaultEntry::from_bytes("real_secret.txt", b"Top-secret coordinates 35.6762 N".to_vec(), 0)
                .unwrap(),
            VaultEntry::from_bytes("key.bin", vec![0xDE, 0xAD, 0xBE, 0xEF], 0).unwrap(),
        ],
    };

    for mode in [
        EmbeddingMode::PngV2HillStc7,
        EmbeddingMode::PngV3HillStc10,
        EmbeddingMode::PngV4TernaryStc,
    ] {
        let mut opts = HideOptions::default();
        opts.embedding_mode = mode;
        opts.oxipng_preset = 0;

        // Equal passwords must be rejected cleanly
        let same_err = hide_dual_png_in_memory(&cover, &decoy, b"same", &hidden, b"same", &opts);
        assert!(matches!(same_err, Err(RibbonError::InvalidInput(_))));

        let dual = hide_dual_png_in_memory(
            &cover,
            &decoy,
            b"decoy-password-A",
            &hidden,
            b"hidden-password-B",
            &opts,
        )
        .unwrap();
        assert_eq!(dual.hidden_mode, mode);

        // Password A unlocks ONLY Vault A
        let ex_a = extract_vault_from_memory(
            &dual.stego_png,
            b"decoy-password-A",
            &ExtractOptions::default(),
        )
        .unwrap();
        assert_eq!(ex_a.vault.entries.len(), 1);
        assert_eq!(ex_a.vault.entries[0].sanitized_name, "recipe.txt");
        assert_eq!(
            ex_a.vault.entries[0].data.as_slice(),
            b"Strawberry shortcake decoy recipe."
        );

        // Password B unlocks ONLY Vault B
        let ex_b = extract_vault_from_memory(
            &dual.stego_png,
            b"hidden-password-B",
            &ExtractOptions::default(),
        )
        .unwrap();
        assert_eq!(ex_b.embedding_mode, mode);
        assert_eq!(ex_b.vault.entries.len(), 2);
        assert_eq!(ex_b.vault.entries[0].sanitized_name, "real_secret.txt");
        assert_eq!(
            ex_b.vault.entries[0].data.as_slice(),
            b"Top-secret coordinates 35.6762 N"
        );
        assert_eq!(ex_b.vault.entries[1].sanitized_name, "key.bin");
        assert_eq!(ex_b.vault.entries[1].data.as_slice(), &[0xDE, 0xAD, 0xBE, 0xEF]);

        // Clean cover and wrong passphrase both fail identically
        let wrong_res = extract_vault_from_memory(
            &dual.stego_png,
            b"wrong-password-C",
            &ExtractOptions::default(),
        );
        let clean_res =
            extract_vault_from_memory(&cover, b"wrong-password-C", &ExtractOptions::default());
        assert!(matches!(wrong_res, Err(RibbonError::AuthenticationFailed)));
        assert!(matches!(clean_res, Err(RibbonError::AuthenticationFailed)));
    }
    let _ = SystemTime::now().duration_since(UNIX_EPOCH);
}
