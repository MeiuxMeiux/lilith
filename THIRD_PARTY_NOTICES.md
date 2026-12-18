# Third-party notices

Lilith (MIT) is built on the work below. Each component keeps its own license; full license
texts ship inside each crate's source (crates.io) or next to the vendored file.

## Fonts (SIL Open Font License 1.1, texts in `ui/kit/fonts/licenses/`)
Albert Sans, Atkinson Hyperlegible, Fraunces, Inter, JetBrains Mono, Lora, Outfit,
Playfair Display, Victor Mono.

## Vendored browser code (`vendor/vizeiux/`, pinned in `vendor/vizeiux.lock`)
- Vizeiux lite: the audio visualizer behind `li-viz`.
- butterchurn and its preset packs: MIT (`vendor/vizeiux/vendor/`).

## Rust crates
Generated with `cargo deny list -l license -f tsv` from `Cargo.lock`. Where a crate lists more
than one license, its SPDX expression either offers a choice or combines them; where a choice
includes GPL-2.0-only (self_cell), Lilith uses the permissive option. `deny.toml` allows
permissive licenses only.

| Crate | License(s) |
|---|---|
| adler2@2.0.1 | 0BSD, Apache-2.0, MIT |
| aead@0.5.2 | Apache-2.0, MIT |
| aead@0.6.1 | Apache-2.0, MIT |
| aes@0.9.4 | Apache-2.0, MIT |
| aes-gcm@0.11.1 | Apache-2.0, MIT |
| aes-kw@0.3.1 | Apache-2.0, MIT |
| age@0.11.5 | Apache-2.0, MIT |
| age-core@0.11.0 | Apache-2.0, MIT |
| alloc-no-stdlib@3.0.0 | BSD-3-Clause |
| alloc-stdlib@0.3.0 | BSD-3-Clause |
| arc-swap@1.9.5 | Apache-2.0, MIT |
| argon2@0.5.3 | Apache-2.0, MIT |
| arrayref@0.3.9 | BSD-2-Clause |
| arrayvec@0.7.8 | Apache-2.0, MIT |
| asn1-rs@0.7.2 | Apache-2.0, MIT |
| asn1-rs-derive@0.6.0 | Apache-2.0, MIT |
| asn1-rs-impl@0.2.0 | Apache-2.0, MIT |
| atomic-waker@1.1.2 | Apache-2.0, MIT |
| autocfg@1.5.1 | Apache-2.0, MIT |
| axum@0.8.9 | MIT |
| axum-core@0.5.6 | MIT |
| base16ct@1.0.0 | Apache-2.0, MIT |
| base64@0.21.7 | Apache-2.0, MIT |
| base64@0.22.1 | Apache-2.0, MIT |
| base64@0.23.1 | Apache-2.0, MIT |
| base64ct@1.8.3 | Apache-2.0, MIT |
| basic-toml@0.1.10 | Apache-2.0, MIT |
| bech32@0.9.1 | MIT |
| bitflags@1.3.2 | Apache-2.0, MIT |
| bitflags@2.13.2 | Apache-2.0, MIT |
| blake2@0.10.6 | Apache-2.0, MIT |
| block-buffer@0.10.4 | Apache-2.0, MIT |
| block-buffer@0.12.1 | Apache-2.0, MIT |
| block-padding@0.4.2 | Apache-2.0, MIT |
| brotli-decompressor@6.3.2 | BSD-3-Clause, MIT |
| bytemuck@1.25.2 | Apache-2.0, MIT, Zlib |
| byteorder-lite@0.1.0 | MIT, Unlicense |
| bytes@1.12.2 | MIT |
| cbc@0.2.1 | Apache-2.0, MIT |
| cc@1.11.2 | Apache-2.0, MIT |
| cfg-if@1.0.5 | Apache-2.0, MIT |
| chacha20@0.10.2 | Apache-2.0, MIT |
| chacha20@0.9.1 | Apache-2.0, MIT |
| chacha20poly1305@0.10.1 | Apache-2.0, MIT |
| chacha20poly1305@0.11.0 | Apache-2.0, MIT |
| cipher@0.4.4 | Apache-2.0, MIT |
| cipher@0.5.2 | Apache-2.0, MIT |
| cmov@0.5.4 | Apache-2.0, MIT |
| color_quant@1.1.0 | MIT |
| const-oid@0.10.3 | Apache-2.0, MIT |
| constant_time_eq@0.6.1 | Apache-2.0, CC0-1.0, MIT-0 |
| cookie-factory@0.3.3 | MIT |
| core_maths@0.1.1 | MIT |
| cpubits@0.1.1 | Apache-2.0, MIT |
| cpufeatures@0.2.17 | Apache-2.0, MIT |
| cpufeatures@0.3.1 | Apache-2.0, MIT |
| crc32fast@1.5.5 | Apache-2.0, MIT |
| crypto-bigint@0.7.11 | Apache-2.0, MIT |
| crypto-common@0.1.7 | Apache-2.0, MIT |
| crypto-common@0.2.2 | Apache-2.0, MIT |
| crypto-glue@0.2.2 | MPL-2.0 |
| crypto-primes@0.7.2 | Apache-2.0, MIT |
| ctr@0.10.1 | Apache-2.0, MIT |
| cts@0.7.0 | Apache-2.0, MIT |
| ctutils@0.4.8 | Apache-2.0, MIT |
| curve25519-dalek@4.1.3 | BSD-3-Clause |
| curve25519-dalek@5.1.0 | BSD-3-Clause |
| curve25519-dalek-derive@0.1.1 | Apache-2.0, MIT |
| darling@0.24.1 | MIT |
| darling_core@0.24.1 | MIT |
| darling_macro@0.24.1 | MIT |
| data-encoding@2.11.1 | MIT |
| data-url@0.3.2 | Apache-2.0, MIT |
| der@0.8.3 | Apache-2.0, MIT |
| der-parser@10.0.0 | Apache-2.0, MIT |
| der_derive@0.8.0 | Apache-2.0, MIT |
| deranged@0.5.9 | Apache-2.0, MIT |
| digest@0.10.7 | Apache-2.0, MIT |
| digest@0.11.3 | Apache-2.0, MIT |
| displaydoc@0.2.7 | Apache-2.0, MIT |
| ecdsa@0.17.1 | Apache-2.0, MIT |
| ed25519@3.0.0 | Apache-2.0, MIT |
| ed25519-dalek@3.0.0 | BSD-3-Clause |
| elliptic-curve@0.14.3 | Apache-2.0, MIT |
| equivalent@1.0.3 | Apache-2.0, MIT |
| errno@0.3.15 | Apache-2.0, MIT |
| fallible-iterator@0.3.0 | Apache-2.0, MIT |
| fallible-streaming-iterator@0.1.9 | Apache-2.0, MIT |
| fastrand@2.5.0 | Apache-2.0, MIT |
| fdeflate@0.3.7 | Apache-2.0, MIT |
| ff@0.14.0 | Apache-2.0, MIT |
| find-crate@0.6.3 | Apache-2.0, MIT |
| find-msvc-tools@0.1.15 | Apache-2.0, MIT |
| flagset@0.4.7 | Apache-2.0 |
| flate2@1.1.11 | Apache-2.0, MIT |
| float-cmp@0.9.0 | MIT |
| fluent@0.16.1 | Apache-2.0, MIT |
| fluent-bundle@0.15.3 | Apache-2.0, MIT |
| fluent-langneg@0.13.1 | Apache-2.0, MIT |
| fluent-syntax@0.11.1 | Apache-2.0, MIT |
| foldhash@0.2.0 | Zlib |
| fontdb@0.23.0 | MIT |
| form_urlencoded@1.2.3 | Apache-2.0, MIT |
| futures@0.3.34 | Apache-2.0, MIT |
| futures-channel@0.3.34 | Apache-2.0, MIT |
| futures-core@0.3.34 | Apache-2.0, MIT |
| futures-executor@0.3.34 | Apache-2.0, MIT |
| futures-io@0.3.34 | Apache-2.0, MIT |
| futures-macro@0.3.34 | Apache-2.0, MIT |
| futures-sink@0.3.34 | Apache-2.0, MIT |
| futures-task@0.3.34 | Apache-2.0, MIT |
| futures-util@0.3.34 | Apache-2.0, MIT |
| generic-array@0.14.7 | MIT |
| getrandom@0.2.17 | Apache-2.0, MIT |
| getrandom@0.3.4 | Apache-2.0, MIT |
| getrandom@0.4.3 | Apache-2.0, MIT |
| ghash@0.6.0 | Apache-2.0, MIT |
| gif@0.14.2 | Apache-2.0, MIT |
| group@0.14.0 | Apache-2.0, MIT |
| half@2.7.1 | Apache-2.0, MIT |
| hashbrown@0.17.1 | Apache-2.0, MIT |
| hashlink@0.12.2 | Apache-2.0, MIT |
| hex@0.4.3 | Apache-2.0, MIT |
| hkdf@0.12.4 | Apache-2.0, MIT |
| hkdf@0.13.0 | Apache-2.0, MIT |
| hmac@0.12.1 | Apache-2.0, MIT |
| hmac@0.13.0 | Apache-2.0, MIT |
| http@1.5.0 | Apache-2.0, MIT |
| http-body@1.1.0 | MIT |
| http-body-util@0.1.5 | MIT |
| httparse@1.10.1 | Apache-2.0, MIT |
| httpdate@1.0.3 | Apache-2.0, MIT |
| hybrid-array@0.4.15 | Apache-2.0, MIT |
| hyper@1.12.0 | MIT |
| hyper-rustls@0.27.10 | Apache-2.0, ISC, MIT |
| hyper-util@0.1.21 | MIT |
| i18n-config@0.4.8 | MIT |
| i18n-embed@0.15.4 | MIT |
| i18n-embed-fl@0.9.4 | MIT |
| i18n-embed-impl@0.8.4 | MIT |
| icu_collections@2.4.0 | Unicode-3.0 |
| icu_locale_core@2.4.0 | Unicode-3.0 |
| icu_normalizer@2.4.0 | Unicode-3.0 |
| icu_normalizer_data@2.4.0 | Unicode-3.0 |
| icu_properties@2.4.0 | Unicode-3.0 |
| icu_properties_data@2.4.0 | Unicode-3.0 |
| icu_provider@2.4.0 | Unicode-3.0 |
| ident_case@1.0.1 | Apache-2.0, MIT |
| idna@1.1.0 | Apache-2.0, MIT |
| idna_adapter@1.2.2 | Apache-2.0, MIT |
| image@0.25.10 | Apache-2.0, MIT |
| image-webp@0.2.4 | Apache-2.0, MIT |
| imagesize@0.13.0 | MIT |
| indexmap@2.14.2 | Apache-2.0, MIT |
| inout@0.1.4 | Apache-2.0, MIT |
| inout@0.2.6 | Apache-2.0, MIT |
| intl-memoizer@0.5.3 | Apache-2.0, MIT |
| intl_pluralrules@7.0.2 | Apache-2.0, MIT |
| io_tee@0.1.1 | Apache-2.0, MIT |
| ipnet@2.12.2 | Apache-2.0, MIT |
| itoa@1.0.19 | Apache-2.0, MIT |
| jiff@0.2.46 | MIT, Unlicense |
| jiff-core@0.1.8 | MIT, Unlicense |
| jiff-tzdb@0.1.10 | MIT, Unlicense |
| jobserver@0.1.35 | Apache-2.0, MIT |
| kbkdf@0.1.0-rc.1 | Apache-2.0, MIT |
| kurbo@0.11.3 | Apache-2.0, MIT |
| lazy_static@1.5.1 | Apache-2.0, MIT |
| libc@0.2.191 | Apache-2.0, MIT |
| libm@0.2.16 | MIT |
| libsqlite3-sys@0.40.0 | MIT |
| linux-raw-sys@0.12.1 | Apache-2.0, Apache-2.0 WITH LLVM-exception, MIT |
| litemap@0.8.3 | Unicode-3.0 |
| lock_api@0.4.14 | Apache-2.0, MIT |
| log@0.4.35 | Apache-2.0, MIT |
| matchit@0.8.4 | BSD-3-Clause, MIT |
| md5@0.8.1 | Apache-2.0, MIT |
| memchr@2.8.3 | MIT, Unlicense |
| mime@0.3.18 | Apache-2.0, MIT |
| mime_guess@2.0.5 | MIT |
| minijinja@3.1.0 | Apache-2.0 |
| minimal-lexical@0.2.1 | Apache-2.0, MIT |
| miniz_oxide@0.8.9 | Apache-2.0, MIT, Zlib |
| miniz_oxide@0.9.1 | Apache-2.0, MIT, Zlib |
| mio@1.2.5 | MIT |
| moxcms@0.8.1 | Apache-2.0, BSD-3-Clause |
| nom@7.1.3 | MIT |
| num-bigint@0.4.8 | Apache-2.0, MIT |
| num-conv@0.2.2 | Apache-2.0, MIT |
| num-integer@0.1.47 | Apache-2.0, MIT |
| num-traits@0.2.19 | Apache-2.0, MIT |
| oid-registry@0.8.1 | Apache-2.0, MIT |
| once_cell@1.21.4 | Apache-2.0, MIT |
| opaque-debug@0.3.1 | Apache-2.0, MIT |
| openssl-probe@0.2.2 | Apache-2.0, MIT |
| p256@0.14.0 | Apache-2.0, MIT |
| p384@0.14.0 | Apache-2.0, MIT |
| p521@0.14.1 | Apache-2.0, MIT |
| parking_lot@0.12.5 | Apache-2.0, MIT |
| parking_lot_core@0.9.12 | Apache-2.0, MIT |
| password-hash@0.5.0 | Apache-2.0, MIT |
| pbkdf2@0.12.2 | Apache-2.0, MIT |
| pbkdf2@0.13.0 | Apache-2.0, MIT |
| pem-rfc7468@1.0.0 | Apache-2.0, MIT |
| percent-encoding@2.3.2 | Apache-2.0, MIT |
| pico-args@0.5.0 | MIT |
| pin-project@1.1.13 | Apache-2.0, MIT |
| pin-project-internal@1.1.13 | Apache-2.0, MIT |
| pin-project-lite@0.2.19 | Apache-2.0, MIT |
| pkcs1@0.8.0 | Apache-2.0, MIT |
| pkcs5@0.8.1 | Apache-2.0, MIT |
| pkcs8@0.11.0 | Apache-2.0, MIT |
| pkg-config@0.3.34 | Apache-2.0, MIT |
| png@0.17.16 | Apache-2.0, MIT |
| png@0.18.1 | Apache-2.0, MIT |
| poly1305@0.8.0 | Apache-2.0, MIT |
| poly1305@0.9.1 | Apache-2.0, MIT |
| polyval@0.7.3 | Apache-2.0, MIT |
| potential_utf@0.1.6 | Unicode-3.0 |
| powerfmt@0.2.1 | Apache-2.0, MIT |
| ppv-lite86@0.2.21 | Apache-2.0, MIT |
| primefield@0.14.0 | Apache-2.0, MIT |
| primeorder@0.14.0 | Apache-2.0, MIT |
| proc-macro-error-attr2@2.0.0 | Apache-2.0, MIT |
| proc-macro-error2@2.0.1 | Apache-2.0, MIT |
| proc-macro2@1.0.107 | Apache-2.0, MIT |
| pxfm@0.1.30 | Apache-2.0, BSD-3-Clause |
| quick-error@2.0.1 | Apache-2.0, MIT |
| quote@1.0.47 | Apache-2.0, MIT |
| r2d2@0.8.10 | Apache-2.0, MIT |
| r2d2_sqlite@0.37.1 | MIT |
| rand@0.10.4 | Apache-2.0, MIT |
| rand@0.8.8 | Apache-2.0, MIT |
| rand_chacha@0.10.0 | Apache-2.0, MIT |
| rand_chacha@0.3.1 | Apache-2.0, MIT |
| rand_core@0.10.1 | Apache-2.0, MIT |
| rand_core@0.6.4 | Apache-2.0, MIT |
| reqwest@0.12.28 | Apache-2.0, MIT |
| resvg@0.45.1 | Apache-2.0, MIT |
| rfc6979@0.6.0 | Apache-2.0, MIT |
| rgb@0.8.53 | MIT |
| ring@0.17.14 | Apache-2.0, ISC |
| roxmltree@0.20.0 | Apache-2.0, MIT |
| rsa@0.10.0-rc.19 | Apache-2.0, MIT |
| rusqlite@0.42.0 | MIT |
| rust-embed@8.14.0 | MIT |
| rust-embed-impl@8.14.0 | MIT |
| rust-embed-utils@8.14.0 | MIT |
| rustc-hash@1.1.0 | Apache-2.0, MIT |
| rustc-hash@2.1.3 | Apache-2.0, MIT |
| rustc_version@0.4.1 | Apache-2.0, MIT |
| rusticata-macros@4.1.0 | Apache-2.0, MIT |
| rustix@1.1.6 | Apache-2.0, Apache-2.0 WITH LLVM-exception, MIT |
| rustls@0.23.46 | Apache-2.0, ISC, MIT |
| rustls-native-certs@0.8.5 | Apache-2.0, ISC, MIT |
| rustls-pki-types@1.16.0 | Apache-2.0, MIT |
| rustls-webpki@0.103.17 | ISC |
| rustversion@1.0.23 | Apache-2.0, MIT |
| rustybuzz@0.20.1 | MIT |
| ryu@1.0.23 | Apache-2.0, BSL-1.0 |
| salsa20@0.10.2 | Apache-2.0, MIT |
| salsa20@0.11.0 | Apache-2.0, MIT |
| same-file@1.0.6 | MIT, Unlicense |
| scheduled-thread-pool@0.2.7 | Apache-2.0, MIT |
| scopeguard@1.2.0 | Apache-2.0, MIT |
| scrypt@0.11.0 | Apache-2.0, MIT |
| scrypt@0.12.0 | Apache-2.0, MIT |
| sec1@0.8.1 | Apache-2.0, MIT |
| secrecy@0.10.3 | Apache-2.0, MIT |
| self_cell@0.10.3 | Apache-2.0 |
| self_cell@1.3.0 | Apache-2.0, GPL-2.0-only |
| semver@1.0.28 | Apache-2.0, MIT |
| serde@1.0.230 | Apache-2.0, MIT |
| serde_cbor_2@0.13.0 | Apache-2.0, MIT |
| serde_core@1.0.230 | Apache-2.0, MIT |
| serde_derive@1.0.230 | Apache-2.0, MIT |
| serde_json@1.0.157 | Apache-2.0, MIT |
| serde_path_to_error@0.1.20 | Apache-2.0, MIT |
| serde_spanned@0.6.9 | Apache-2.0, MIT |
| serde_urlencoded@0.7.1 | Apache-2.0, MIT |
| serde_with@3.24.0 | Apache-2.0, MIT |
| serde_with_macros@3.24.0 | Apache-2.0, MIT |
| sha1@0.11.0 | Apache-2.0, MIT |
| sha2@0.10.9 | Apache-2.0, MIT |
| sha2@0.11.1 | Apache-2.0, MIT |
| shlex@2.0.1 | Apache-2.0, MIT |
| signal-hook-registry@1.4.8 | Apache-2.0, MIT |
| signature@3.0.0 | Apache-2.0, MIT |
| simd-adler32@0.3.10 | MIT |
| simplecss@0.2.2 | Apache-2.0, MIT |
| siphasher@1.0.4 | Apache-2.0, MIT |
| slab@0.4.12 | MIT |
| slotmap@1.1.1 | Zlib |
| smallvec@1.16.6 | Apache-2.0, MIT |
| socket2@0.6.5 | Apache-2.0, MIT |
| spki@0.8.1 | Apache-2.0, MIT |
| stable_deref_trait@1.2.1 | Apache-2.0, MIT |
| strict-num@0.1.1 | MIT |
| strsim@0.11.1 | MIT |
| subtle@2.6.1 | BSD-3-Clause |
| svgtypes@0.15.3 | Apache-2.0, MIT |
| syn@2.0.119 | Apache-2.0, MIT |
| syn@3.0.10 | Apache-2.0, MIT |
| sync_wrapper@1.0.2 | Apache-2.0 |
| synstructure@0.13.2 | MIT |
| synstructure@0.14.0 | MIT |
| tempfile@3.27.0 | Apache-2.0, MIT |
| thiserror@1.0.69 | Apache-2.0, MIT |
| thiserror@2.0.21 | Apache-2.0, MIT |
| thiserror-impl@1.0.69 | Apache-2.0, MIT |
| thiserror-impl@2.0.21 | Apache-2.0, MIT |
| time@0.3.55 | Apache-2.0, MIT |
| time-core@0.1.9 | Apache-2.0, MIT |
| time-macros@0.2.32 | Apache-2.0, MIT |
| tiny-skia@0.11.4 | BSD-3-Clause |
| tiny-skia-path@0.11.4 | BSD-3-Clause |
| tinystr@0.8.5 | Unicode-3.0 |
| tinyvec@1.13.3 | Apache-2.0, MIT, Zlib |
| tokio@1.54.1 | MIT |
| tokio-macros@2.7.2 | MIT |
| tokio-rustls@0.26.6 | Apache-2.0, MIT |
| toml@0.5.11 | Apache-2.0, MIT |
| toml@0.8.23 | Apache-2.0, MIT |
| toml_datetime@0.6.11 | Apache-2.0, MIT |
| toml_edit@0.22.27 | Apache-2.0, MIT |
| toml_write@0.1.2 | Apache-2.0, MIT |
| tower@0.5.3 | MIT |
| tower-http@0.6.11 | MIT |
| tower-layer@0.3.3 | MIT |
| tower-service@0.3.3 | MIT |
| tracing@0.1.44 | MIT |
| tracing-attributes@0.1.31 | MIT |
| tracing-core@0.1.36 | MIT |
| try-lock@0.2.5 | MIT |
| ttf-parser@0.25.1 | Apache-2.0, MIT |
| type-map@0.5.1 | Apache-2.0, MIT |
| typed-path@0.13.0 | Apache-2.0, MIT |
| typenum@1.20.1 | Apache-2.0, MIT |
| unic-langid@0.9.6 | Apache-2.0, MIT |
| unic-langid-impl@0.9.6 | Apache-2.0, MIT |
| unicase@2.10.0 | Apache-2.0, MIT |
| unicode-bidi@0.3.18 | Apache-2.0, MIT |
| unicode-bidi-mirroring@0.4.0 | Apache-2.0, MIT |
| unicode-ccc@0.4.0 | Apache-2.0, MIT |
| unicode-ident@1.0.27 | Apache-2.0, MIT, Unicode-3.0 |
| unicode-normalization@0.1.26 | Apache-2.0, MIT, Unicode-3.0 |
| unicode-properties@0.1.5 | Apache-2.0, MIT, Unicode-3.0 |
| unicode-script@0.5.9 | Apache-2.0, MIT |
| unicode-vo@0.1.0 | Apache-2.0, MIT |
| universal-hash@0.5.1 | Apache-2.0, MIT |
| universal-hash@0.6.1 | Apache-2.0, MIT |
| untrusted@0.9.0 | ISC |
| url@2.5.9 | Apache-2.0, MIT |
| usvg@0.45.1 | Apache-2.0, MIT |
| utf8_iter@1.1.0 | Apache-2.0, MIT |
| utf_types@1.0.0 | Apache-2.0, MIT |
| uuid@1.29.3 | Apache-2.0, MIT |
| vcpkg@0.2.15 | Apache-2.0, MIT |
| version_check@0.9.5 | Apache-2.0, MIT |
| walkdir@2.5.0 | MIT, Unlicense |
| want@0.3.2 | MIT |
| webauthn-attestation-ca@0.6.2 | MPL-2.0 |
| webauthn-rs@0.6.2 | MPL-2.0 |
| webauthn-rs-core@0.6.2 | MPL-2.0 |
| webauthn-rs-proto@0.6.2 | MPL-2.0 |
| weezl@0.1.12 | Apache-2.0, MIT |
| winnow@0.7.15 | MIT |
| wnaf@0.14.1 | Apache-2.0, MIT |
| writeable@0.6.4 | Unicode-3.0 |
| x25519-dalek@2.0.1 | BSD-3-Clause |
| x509-cert@0.3.0 | Apache-2.0, MIT |
| x509-parser@0.18.1 | Apache-2.0, MIT |
| xmlwriter@0.1.0 | MIT |
| yoke@0.8.4 | Unicode-3.0 |
| yoke-derive@0.8.4 | Unicode-3.0 |
| zerocopy@0.8.63 | Apache-2.0, BSD-2-Clause, MIT |
| zerocopy-derive@0.8.63 | Apache-2.0, BSD-2-Clause, MIT |
| zerofrom@0.1.8 | Unicode-3.0 |
| zerofrom-derive@0.1.8 | Unicode-3.0 |
| zeroize@1.9.2 | Apache-2.0, MIT |
| zeroize_derive@1.5.0 | Apache-2.0, MIT |
| zerotrie@0.2.5 | Unicode-3.0 |
| zerovec@0.11.9 | Unicode-3.0 |
| zerovec-derive@0.11.7 | Unicode-3.0 |
| zip@9.7.3 | MIT |
| zmij@1.0.23 | MIT |
| zstd@0.13.5 | BSD-3-Clause |
| zstd-safe@7.4.1 | BSD-3-Clause |
| zstd-sys@2.1.3+zstd.1.5.7 | BSD-2-Clause, BSD-3-Clause |
| zune-core@0.5.3 | Apache-2.0, MIT, Zlib |
| zune-jpeg@0.5.15 | Apache-2.0, MIT, Zlib |
