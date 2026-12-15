// Spec 1961 fixture: a Go module importing cryptography.
// import "crypto/des" (a comment names DES; it is not imported)
package main

import (
	"crypto/aes"
	"crypto/sha256"
	"crypto/tls"

	"golang.org/x/crypto/argon2"
)

const note = "crypto/des"

func main() {
	_, _ = aes.NewCipher(make([]byte, 16))
	_ = sha256.Sum256([]byte(note))
	_ = tls.Config{MinVersion: tls.VersionTLS12}
	_ = argon2.IDKey([]byte("waybill-fixture"), []byte("salt"), 1, 64*1024, 4, 32)
}
