package util

import (
	"crypto/md5"
	"crypto/sha256"
	"testing"
)

func TestSum(t *testing.T) {
	_ = md5.Sum([]byte("waybill-fixture"))
	_ = sha256.Sum256([]byte("waybill-fixture"))
}
