set -x
cd $HOME/Videos
clip() { ffmpeg -v error -y -f lavfi -i "gradients=s=$2:r=$3:c0=0x1b3a5c:c1=0xe0a060:c2=0x402040:c3=0x208070:n=4:d=$4:speed=0.02${NOISE:+,noise=alls=$NOISE:allf=t}" -f lavfi -i "aevalsrc='0.2*sin(2*PI*220*t)*(1+sin(2*PI*2*t))|0.2*sin(2*PI*330*t)*(1+sin(2*PI*3*t))':d=$4" -c:v libx264 -preset veryfast -b:v 3M -maxrate 4M -bufsize 6M -pix_fmt yuv420p -c:a aac -shortest "${@:5}" "$1"; }
printf ';FFMETADATA1\ntitle=The Long Way\n[CHAPTER]\nTIMEBASE=1/1\nSTART=0\nEND=30\ntitle=Opening\n[CHAPTER]\nTIMEBASE=1/1\nSTART=30\nEND=70\ntitle=The first day\n[CHAPTER]\nTIMEBASE=1/1\nSTART=70\nEND=120\ntitle=Home again\n' > /tmp/meta
clip "/tmp/film.mp4" 1280x720 30 120
ffmpeg -v error -y -i /tmp/film.mp4 -i /tmp/meta -map 0 -map_metadata 1 -c copy "The Long Way.mkv"
printf '1\n00:00:00,500 --> 00:01:50,000\nمرحباً بك في Universal OS!\nهذه ترجمة تجريبية، هل تعمل؟\n' > /tmp/utf8.srt
iconv -f utf8 -t cp1256 /tmp/utf8.srt > "The Long Way.ar.srt"
printf '1\n00:00:00,500 --> 00:01:50,000\nWelcome to Universal OS!\n<i>These are subtitles for trying.</i>\n' > "The Long Way.en.srt"
NOISE=6 clip perf.mp4 1280x720 30 60
for n in 1 2 10; do cp /tmp/film.mp4 "Series/Part $n.mp4"; done
ffmpeg -v error -y -f lavfi -i "gradients=s=600x600:c0=0xff5f6d:c1=0x4a2fbd:c2=0xffc371:n=3:d=1" -frames:v 1 /tmp/cover.jpg
cd $HOME/Music/Album
song() { ffmpeg -v error -y -f lavfi -i "aevalsrc='0.4*(mod($2*t,1)-0.5)*exp(-3*mod(t,0.5))+0.3*(mod($2*2.5*t,1)-0.5)*exp(-5*mod(t,0.25))+0.5*(random(0)-0.5)*exp(-20*mod(t,0.25))|0.5*(mod($2*1.5*t,1)-0.5)*exp(-3*mod(t,0.5))':d=60:s=44100" ${3:+-i "$3"} -map 0:a ${3:+-map 1:v -c:v mjpeg -disposition:v attached_pic} -metadata title="$4" -metadata artist="The Test Tones" -metadata album="Waves" -metadata date=2026 -c:a libmp3lame -b:a 192k -id3v2_version 3 "$1"; }
song "01 Morning.mp3" 220 /tmp/cover.jpg "Morning"
song "02 Noon.mp3" 330 /tmp/cover.jpg "Noon"
printf '[ti:Morning]\n[00:00.50]The sun is coming up\n[00:03.00]Over the quiet river\n[00:06.00]And all the lights go out\n[00:09.00]One after another\n[00:12.00]\n[00:14.00]صباح الخير يا نهر\n[00:17.00]We are on our way\n[00:20.00]To the other side\n' > "01 Morning.lrc"
mkdir -p ../Plain; cd ../Plain; song "Evening.mp3" 260 "" "Evening Song Without a Cover"
ffmpeg -v error -y -i /tmp/film.mp4 -t 8 -vf "setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv,zscale=t=linear:npl=203,format=gbrpf32le,zscale=p=bt2020:t=smpte2084:m=bt2020nc:r=tv:npl=203,format=yuv420p10le" -an -c:v libx265 -preset ultrafast -x265-params "log-level=error:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc" -color_primaries bt2020 -color_trc smpte2084 -colorspace bt2020nc $HOME/Videos/hdr.mkv
pixel() { ffmpeg -v error -y "${@:2}" -frames:v 1 -an -sn -f rawvideo /tmp/o.bin; echo "THUMB $1 $(od -An -tu1 -j $((100*208*4+160)) -N 8 /tmp/o.bin)"; }
F="$HOME/Videos/The Long Way.mkv"
pixel now -skip_frame nokey -noaccurate_seek -ss 78 -i "$F" -vf scale=208:118:flags=fast_bilinear,format=bgra
pixel allframes -ss 78 -i "$F" -vf scale=208:118:flags=fast_bilinear,format=bgra
pixel bilinear -skip_frame nokey -noaccurate_seek -ss 78 -i "$F" -vf scale=208:118:flags=bilinear,format=bgra
pixel two -skip_frame nokey -noaccurate_seek -ss 78 -i "$F" -vf scale=208:118:flags=fast_bilinear,format=yuv420p,scale=208:118:flags=bicubic,format=bgra
pixel area -skip_frame nokey -noaccurate_seek -ss 78 -i "$F" -vf scale=208:118:flags=area,format=bgra
pixel accurate -skip_frame nokey -noaccurate_seek -ss 78 -i "$F" -vf scale=208:118:flags=bilinear+accurate_rnd+full_chroma_int,format=bgra
ls -lR $HOME
