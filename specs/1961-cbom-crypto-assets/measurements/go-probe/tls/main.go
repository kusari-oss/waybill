package main

import (
	"crypto/tls"
	"fmt"
)

func main() {
	c := &tls.Config{MinVersion: tls.VersionTLS12}
	fmt.Println(c.MinVersion)
}
