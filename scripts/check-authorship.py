"""Every commit is by the owner (or GitHub's own merge and update bots), with no extra credits."""

import re
import subprocess
import sys

OWNER = ("Shahrukh Khalid", "90670731+Shahrukhalid@users.noreply.github.com")
COMMITTERS = {OWNER, ("GitHub", "noreply@github.com")}
AUTHORS = {OWNER, ("dependabot[bot]", "49699333+dependabot[bot]@users.noreply.github.com")}
CREDIT = re.compile(r"^(co-authored-by|generated (with|by)|assisted-by)\b", re.I | re.M)

log = subprocess.check_output(["git", "log", "--format=%H%x1f%an%x1f%ae%x1f%cn%x1f%ce%x1f%B%x1e"], text=True)
problems = []
for entry in filter(str.strip, log.split("\x1e")):
    sha, author, author_mail, committer, committer_mail, message = entry.strip().split("\x1f")
    if (author, author_mail) not in AUTHORS:
        problems.append(f"{sha[:8]}: author is {author} <{author_mail}>")
    if (committer, committer_mail) not in COMMITTERS:
        problems.append(f"{sha[:8]}: committer is {committer} <{committer_mail}>")
    if CREDIT.search(message):
        problems.append(f"{sha[:8]}: the message credits someone else")

files = subprocess.check_output(["git", "ls-files", "-z"], text=True).split("\0")
for name in filter(None, files):
    try:
        text = open(name, encoding="utf-8").read()
    except (UnicodeDecodeError, IsADirectoryError):
        continue
    if name != "scripts/check-authorship.py" and CREDIT.search(text):
        problems.append(f"{name}: contains a credit line")

print("\n".join(problems) or "Authorship is clean.")
sys.exit(bool(problems))
