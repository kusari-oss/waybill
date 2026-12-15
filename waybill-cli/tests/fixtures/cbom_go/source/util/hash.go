package util

import "crypto/sha256"

// Sum hashes b.
func Sum(b []byte) [32]byte { return sha256.Sum256(b) }
