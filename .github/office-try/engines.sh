#!/bin/bash
# Without a window: opens, prints and saves the test files with the Craft programs and with LibreOffice.
export HOME=/tmp/home; mkdir -p $HOME /out/pages /out/round
cd /docs
ref() { soffice --headless --convert-to pdf --outdir "$2" "$1" > /dev/null 2>&1; }
pages() { pdftoppm -r 50 -l 4 -png "$1" "$2" 2>/dev/null; }
say() { echo "$*" | tee -a /out/engines.txt; }
one() { # file cli-kind
  f=$1; b=$(basename "$f"); k=${b##*.}; t=/tmp/w/$b; mkdir -p $t
  ref "$f" $t; [ -f "$t/${b%.*}.pdf" ] && mv "$t/${b%.*}.pdf" $t/ref.pdf
  s=$(date +%s%N)
  case $k in
    docx) timeout 120 $WORD convert "$f" $t/craft.pdf > $t/log 2>&1; r1=$?; timeout 120 $WORD run --file "$f" --save $t/saved.docx >> $t/log 2>&1; r2=$?;;
    xlsx|xlsm) r1=-; timeout 120 $GRID run --in "$f" --out $t/saved.$k --quiet > $t/log 2>&1; r2=$?;;
    pptx) timeout 180 $DECK convert "$f" $t/craft.pdf > $t/log 2>&1; r1=$?; timeout 120 $DECK run --in "$f" --save $t/saved.pptx >> $t/log 2>&1; r2=$?;;
  esac
  ms=$(( ($(date +%s%N) - s) / 1000000 ))
  if [ -f $t/saved.$k ]; then ref $t/saved.$k $t; mv $t/saved.pdf $t/after.pdf 2>/dev/null; fi
  n() { pdfinfo "$1" 2>/dev/null | awk '/^Pages/{print $2}'; }
  lost=$(comm -23 <(unzip -Z1 "$f" 2>/dev/null | sort) <(unzip -Z1 $t/saved.$k 2>/dev/null | sort) | tr '\n' ' ' | cut -c1-600)
  say "$b | print $r1 save $r2 | ${ms} ms | pages ref $(n $t/ref.pdf) craft $(n $t/craft.pdf) after saving $(n $t/after.pdf) | parts gone: $lost"
  if [ -f $t/saved.$k ]; then
    unzip -qo "$f" -d $t/x; unzip -qo $t/saved.$k -d $t/y; chmod -R u+rX $t/x $t/y
    say "   guard: $(/tmp/compare $t/x $t/y)"; say "   tags: $(python3 -I /try/tags.py $t/x $t/y)"
  fi
  if [ $k = docx ] && [ -f $t/saved.docx ]; then timeout 120 $WORD convert $t/saved.docx $t/own.pdf > /dev/null 2>&1; say "   own pages after saving: $(n $t/own.pdf)"; fi
  case $b in 60329*|arabic*|WithChart*|WithDrawing*|WordWith*|tdf146973*|dataVal*|delins*) mkdir -p /out/saved; cp $t/saved.$k /out/saved/$b;; esac
  tail -3 $t/log | cut -c1-300 >> /out/engines.txt
  pages $t/ref.pdf $t/a; pages $t/craft.pdf $t/b; pages $t/after.pdf $t/c
  for x in a b c; do montage $t/$x-*.png -tile 4x1 -geometry +4+4 -background gray $t/$x.png 2>/dev/null || convert -size 400x100 xc:pink $t/$x.png; done
  convert $t/a.png $t/b.png $t/c.png -append -quality 80 "/out/pages/$b.jpg"
}
export -f one ref pages say; export WORD GRID DECK
# The guard is newer than the programs: it only compares.
find /docs -type f -name '*.*x' | sort | xargs -P 1 -I{} bash -c 'one "{}"'
