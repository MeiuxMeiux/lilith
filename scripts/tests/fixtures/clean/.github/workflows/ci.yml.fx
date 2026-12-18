name: ci
on:
  workflow_dispatch:
  push:
    branches: [main]
jobs:
  check:
    if: contains(github.event.head_commit.message, '[ci]')
    runs-on: ubuntu-latest
