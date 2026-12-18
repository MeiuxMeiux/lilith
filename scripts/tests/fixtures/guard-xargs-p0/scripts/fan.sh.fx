#!/usr/bin/env bash
printf "%s\n" a b | xargs -P 0 -n1 echo
