#!/bin/sh
# Host-only mechanism test. Java 21 (full JDK) required; writes only to a temporary directory.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cp "$here/Request.java" "$here/DirectBudget.java" "$tmp/"
cd "$tmp"
java -m jdk.compiler/com.sun.tools.javac.Main DirectBudget.java Request.java
for mode in default disabled concurrent; do
    case "$mode" in
        default)    set -- -XX:-DisableExplicitGC -XX:-ExplicitGCInvokesConcurrent ;;
        disabled)   set -- -XX:+DisableExplicitGC -XX:-ExplicitGCInvokesConcurrent ;;
        concurrent) set -- -XX:-DisableExplicitGC -XX:+ExplicitGCInvokesConcurrent ;;
    esac
    printf '\n[%s] limited direct allocation\n' "$mode"
    result=0
    java -Xms96m -Xmx96m -XX:+UseG1GC -XX:MaxDirectMemorySize=4m "$@" -cp . DirectBudget || result=$?
    printf 'program exit: %s (3 = caught direct-buffer budget OOM)\n' "$result"
    printf '[%s] isolated explicit collection\n' "$mode"
    java -Xms96m -Xmx96m -XX:+UseG1GC -Xlog:gc "$@" -cp . Request
done
