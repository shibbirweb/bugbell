#!/usr/bin/env bash
# Usage:
#   changelog-section.sh check [file]                      check the format of CHANGELOG.md
#   changelog-section.sh print <version|Unreleased> [file] print one section's body (release notes)
#   changelog-section.sh release <version> <date> [file]   turn [Unreleased] into [version] - date
set -euo pipefail

main() {
  local command="${1:-}"
  case "$command" in
    check)
      check_format "${2:-CHANGELOG.md}"
      ;;
    print)
      if [ $# -lt 2 ]; then
        usage
      fi
      print_section "$2" "${3:-CHANGELOG.md}"
      ;;
    release)
      if [ $# -lt 3 ]; then
        usage
      fi
      release_section "$2" "$3" "${4:-CHANGELOG.md}"
      ;;
    *)
      usage
      ;;
  esac
}

usage() {
  echo "usage: changelog-section.sh check [file]" >&2
  echo "       changelog-section.sh print <version|Unreleased> [file]" >&2
  echo "       changelog-section.sh release <version> <date> [file]" >&2
  exit 2
}

check_format() {
  local changelog_file="$1"
  require_file "$changelog_file"
  local em_dash=$'\xe2\x80\x94'
  if grep -n "$em_dash" "$changelog_file" >&2; then
    echo "$changelog_file: the em-dash character is not allowed" >&2
    exit 1
  fi
  awk '
    function fail(message) {
      printf "%s:%d: %s\n", FILENAME, FNR, message > "/dev/stderr"
      errors++
    }
    NR == 1 {
      if ($0 != "# Changelog") {
        fail("the first line must be \"# Changelog\"")
      }
      next
    }
    /^## / {
      sections++
      if (sections == 1) {
        if ($0 != "## [Unreleased]") {
          fail("the first section must be \"## [Unreleased]\"")
        }
      } else if ($0 == "## [Unreleased]") {
        fail("there must be only one \"## [Unreleased]\" section")
      } else if ($0 !~ /^## \[[0-9]+\.[0-9]+\.[0-9]+\] - [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]$/) {
        fail("a version heading must look like \"## [1.2.3] - 2026-01-31\"")
      } else {
        version = $0
        sub(/^## \[/, "", version)
        sub(/\].*$/, "", version)
        if (version in seen) {
          fail("version " version " appears twice")
        }
        seen[version] = 1
      }
      next
    }
    /^### / {
      if (sections == 0) {
        fail("a \"### \" heading must be inside a \"## \" section")
      } else if ($0 != "### Features" && $0 != "### Fixes") {
        fail("a subsection must be \"### Features\" or \"### Fixes\"")
      }
      next
    }
    /^$/ {
      next
    }
    sections == 0 {
      next
    }
    /^- / || /^  / {
      next
    }
    {
      fail("a section holds only \"### \" headings and \"- \" list items: " $0)
    }
    END {
      if (sections == 0) {
        fail("there is no \"## [Unreleased]\" section")
      }
      exit (errors > 0 ? 1 : 0)
    }
  ' "$changelog_file"
}

print_section() {
  local version="$1"
  local changelog_file="$2"
  require_file "$changelog_file"
  if ! awk -v heading="## [$version]" '
    $0 == heading || index($0, heading " - ") == 1 {
      inside = 1
      found = 1
      next
    }
    inside && /^## / {
      inside = 0
    }
    inside {
      lines[++count] = $0
    }
    END {
      first = 1
      while (first <= count && lines[first] == "") {
        first++
      }
      last = count
      while (last >= first && lines[last] == "") {
        last--
      }
      for (line = first; line <= last; line++) {
        print lines[line]
      }
      exit (found ? 0 : 1)
    }
  ' "$changelog_file"; then
    echo "$changelog_file: no section for [$version]" >&2
    exit 1
  fi
}

release_section() {
  local version="$1"
  local release_date="$2"
  local changelog_file="$3"
  check_format "$changelog_file"
  if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "version must look like 1.2.3, got: $version" >&2
    exit 1
  fi
  if ! [[ "$release_date" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]]; then
    echo "date must look like 2026-01-31, got: $release_date" >&2
    exit 1
  fi
  if grep -q "^## \[$version\]" "$changelog_file"; then
    echo "$changelog_file: version $version already has a section" >&2
    exit 1
  fi
  if ! print_section "Unreleased" "$changelog_file" | grep -q '^- '; then
    echo "$changelog_file: the [Unreleased] section is empty, add a line for each change first" >&2
    exit 1
  fi
  local temporary_file="$changelog_file.tmp"
  awk -v version="$version" -v release_date="$release_date" '
    $0 == "## [Unreleased]" && !done {
      print "## [Unreleased]"
      print ""
      print "## [" version "] - " release_date
      done = 1
      next
    }
    {
      print
    }
  ' "$changelog_file" > "$temporary_file"
  mv "$temporary_file" "$changelog_file"
}

require_file() {
  if [ ! -f "$1" ]; then
    echo "$1: file not found" >&2
    exit 1
  fi
}

main "$@"
