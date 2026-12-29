package main

import "fmt"

type Shop struct{}

func (s *Shop) Open() {
	help()
}

func main() {
	s := &Shop{}
	s.Open()
	fmt.Println(len("x"))
}
