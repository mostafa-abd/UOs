#!/bin/bash
# Writes a small project with one known mistake in each language. Usage: project.sh <folder>
set -eu
mkdir -p "$1"/{web,py,cpp,rust/src,.vscode}
cd "$1"
cat > web/helper.js <<'IN'
/** @param {number} a @param {number} b */
exports.addNumbers = (a, b) => a + b;
IN
cat > web/index.js <<'IN'
// @ts-check
const helper = require('./helper.js');

/** @type {number} */
const wrong = 'text';
const { addNumbers } = helper;
let total = 0;
for (let i = 0; i < 3; i++) total = addNumbers(total, i);
console.log(total, wrong);
helper.addNumbers(1, 2);
IN
echo 'const   a = {b:1,c:[1,2,3]};function  f( ){return a}' > web/ugly.js
cat > web/package.json <<'IN'
{ "name": "web", "version": "1.0.0", "private": true }
IN
echo 'def add_numbers(a: int, b: int) -> int:
    return a + b' > py/helper.py
cat > py/main.py <<'IN'
import helper
from helper import add_numbers
total = 0
for i in range(3):
    total = add_numbers(total, i)
print(total)
helper.add_numbers(1, 2)
if total > 100:
    print(missing_name)
IN
cat > web/shape.ts <<'IN'
export function area(width: number, height: number): number {
  return width * height;
}
IN
cat > web/use.ts <<'IN'
import * as shape from './shape';
import { area } from './shape';
const wrong: number = 'text';
let total = 0;
for (let i = 1; i < 4; i++) total = area(total + 1, i);
console.log(total, wrong);
shape.area(1, 2);
IN
echo '#pragma once
namespace helper { inline int add_numbers(int a, int b) { return a + b; } }' > cpp/helper.hpp
cat > cpp/main.cpp <<'IN'
#include "helper.hpp"
#include <cstdio>
int main() {
  int total = helper::add_numbers(1, 2);
  std::printf("%d\n", total + missing_name);
}
IN
cat > cpp/good.cpp <<'IN'
#include "helper.hpp"
#include <cstdio>
int main() {
  int total = helper::add_numbers(1, 2);
  std::printf("%d\n", total);
}
IN
g++ -g -O0 -o cpp/good cpp/good.cpp
cat > rust/Cargo.toml <<'IN'
[package]
name = "sample"
version = "0.1.0"
edition = "2021"
IN
echo 'pub fn add_numbers(a: i32, b: i32) -> i32 { a + b }' > rust/src/helper.rs
cat > rust/src/main.rs <<'IN'
mod helper;
fn main() {
    let total = helper::add_numbers(1, 2);
    println!("{}", total + missing_name);
}
IN
echo 'Notes' > notes.txt
cat > arabic.md <<'IN'
# مرحبا بالعالم

هذا نص عربي طويل لاختبار الكتابة من اليمين إلى اليسار، مع كلمة English في الوسط والرقم 123.

- عنصر أول
- عنصر ثانٍ مع `code` بالداخل
IN
cat > arabic.js <<'IN'
// تعليق عربي: هذه الدالة تجمع رقمين
const title = 'مرحبا بالعالم';
const names = ['أحمد', 'سارة', 'Omar'];
        "اسم": "قيمة",
function greet(name) {
  return `أهلاً ${name}، كيف حالك؟`;
}
IN
echo '*.txt
target' > .gitignore
git init -q -b main .
git add -A
git -c user.name=lab -c user.email=lab@localhost commit -qm 'Start'
git config user.name lab
git config user.email lab@localhost
