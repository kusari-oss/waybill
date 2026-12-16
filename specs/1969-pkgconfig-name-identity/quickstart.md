# Quickstart: spec 1969

## LibreSSL is LibreSSL

```sh
P=tree/libressl/4.4.1/lib/pkgconfig; mkdir -p $P
printf 'prefix=/x\nName: LibreSSL\nVersion: 4.4.1\nRequires: libssl libcrypto\n' > $P/openssl.pc
printf 'prefix=/x\nlibdir=${prefix}/lib\nName: LibreSSL-libcrypto\nVersion: 4.4.1\nLibs: -L${libdir} -lcrypto\n' > $P/libcrypto.pc
printf 'prefix=/x\nlibdir=${prefix}/lib\nName: LibreSSL-libssl\nVersion: 4.4.1\nLibs: -L${libdir} -lssl\n' > $P/libssl.pc
waybill --offline sbom scan --path tree --format cyclonedx-json --output cyclonedx-json=o.json
jq -c '[.. | objects | select((.purl? // "") | test("pkg:generic/(libressl|openssl|libcrypto|libssl)@")) | {purl, cpe}]' o.json
# [{"purl":"pkg:generic/libressl@4.4.1","cpe":"cpe:2.3:a:openbsd:libressl:4.4.1:*:*:*:*:*:*:*"}]
```

## The control

```sh
printf 'Name: GLib\nVersion: 2.84.0\n' > tree/libressl/4.4.1/lib/pkgconfig/glib-2.0.pc
# pkg:generic/glib-2.0@2.84.0, as before
```

## Reproduce R2

```sh
python3 -I -B specs/1969-pkgconfig-name-identity/measurements/name_lines.py /opt/homebrew/Cellar
```
