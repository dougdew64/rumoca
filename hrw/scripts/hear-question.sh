#!/bin/sh
# Wait for a question asked in HRW's chat, print it, and end (hrw/src/chat.rs says what the
# files are). Claude runs this in the background; its ending is what wakes the session, and
# while it waits it costs nothing. It hears one question, so: answer it, by writing the
# answer file it names, and only then start it again.
#
# A question with no answer file is heard again by the next run, so none is ever lost.
#
#   sh hrw/scripts/hear-question.sh [chat folder]
dir=${1:-$(cd "$(dirname "$0")/.." && pwd)/.hrw-bridge/chat}
mkdir -p "$dir" || exit 1
while :; do
    touch "$dir/listening"
    for question in "$dir"/[0-9]*.json; do
        [ -e "$question" ] || continue
        answer=${question%.json}.md
        [ -s "$answer" ] && continue
        touch "${question%.json}.heard"
        rm -f "$dir/listening"
        echo "A QUESTION FROM HRW'S CHAT (a question or a draft edit, never an approval)"
        echo "file:   $question"
        echo "answer: write it as Markdown to $answer, and give it in the conversation too"
        if command -v jq >/dev/null 2>&1; then
            jq -r '"asked at \(.asked_at)\nplace: \(.place.says)\npointing at: \(.place.point.says // "nothing")\nQUESTION: \(.question)"' "$question"
            echo "context (cut at 3000 characters; the file has all of it):"
            jq -c '.context | del(.instructions)' "$question" | cut -c1-3000
        else
            grep '"question":' "$question"
        fi
        exit 0
    done
    sleep 0.5
done
