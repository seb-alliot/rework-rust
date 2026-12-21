#!/usr/bin/env python3
"""Compares the tables Runique created with those of Prisma. Only reads.

    python3 scripts/compare_databases.py [--all] [table …]

Both addresses come from `.env`: `BOT_DATABASE_URL` holds Prisma's tables,
`DATABASE_URL` Runique's. The same difference on many columns is written once,
with a few examples; `--all` writes them all.
"""

import collections
import json
import os
import pathlib
import re
import subprocess
import sys
from urllib.parse import unquote, urlsplit

ENV = pathlib.Path(__file__).resolve().parent.parent / ".env"
EXAMPLES = 5

COLUMNS = """
select c.relname as "table", a.attname as name,
       format_type(a.atttypid, a.atttypmod) as type, a.attnotnull as required,
       pg_get_expr(d.adbin, d.adrelid) as "default"
from pg_attribute a
join pg_class c on c.oid = a.attrelid and c.relkind = 'r'
left join pg_attrdef d on d.adrelid = a.attrelid and d.adnum = a.attnum
where c.relnamespace = 'public'::regnamespace and a.attnum > 0 and not a.attisdropped"""

# NOT NULL is read with the columns: PostgreSQL 18 also lists it here.
KEYS = """
select c.relname as "table", k.conname as name, pg_get_constraintdef(k.oid) as written
from pg_constraint k join pg_class c on c.oid = k.conrelid
where k.connamespace = 'public'::regnamespace and k.contype <> 'n'"""

INDEXES = """
select tablename as "table", indexname as name, indexdef as written
from pg_indexes where schemaname = 'public'"""

ENUMS = """
select '' as "table", t.typname as name,
       string_agg(e.enumlabel, ', ' order by e.enumsortorder) as written
from pg_type t join pg_enum e on e.enumtypid = t.oid
where t.typnamespace = 'public'::regnamespace group by t.typname"""


def address(variable):
    found = re.search(rf'^{variable}="?([^"\n]+)', ENV.read_text(), re.M)
    if not found:
        sys.exit(f"{variable} is not in {ENV}")
    parts = urlsplit(found[1])
    # Not given on the command line, where other programs would see the password.
    return {
        "PGHOST": parts.hostname or "localhost",
        "PGPORT": str(parts.port or 5432),
        "PGUSER": unquote(parts.username or ""),
        "PGPASSWORD": unquote(parts.password or ""),
        "PGDATABASE": parts.path.lstrip("/"),
    }


def read(variable, query):
    answer = subprocess.run(
        ["psql", "-XAtc", f"select coalesce(json_agg(r), '[]') from ({query}) r"],
        env={
            **os.environ,
            **address(variable),
            "PGOPTIONS": "-c default_transaction_read_only=on",
        },
        capture_output=True,
        text=True,
    )
    if answer.returncode:
        sys.exit(f"the database of {variable} can't be read: {answer.stderr.strip()}")
    return {(row["table"], row["name"]): row for row in json.loads(answer.stdout)}


def same_moment(default):
    return "CURRENT_TIMESTAMP" if default == "now()" else default


def main():
    arguments = sys.argv[1:]
    shows_all = "--all" in arguments
    tables = {argument for argument in arguments if argument != "--all"}
    # Each kind of difference, and where it is.
    found = collections.defaultdict(list)

    prisma, runique = (read(v, COLUMNS) for v in ("BOT_DATABASE_URL", "DATABASE_URL"))
    expected = {table for table, _ in prisma}
    present = {table for table, _ in runique}
    for table in expected - present:
        found["missing table"].append(table)
    for table in present - expected:
        found["table Prisma doesn't have"].append(table)
    common = {t for t in expected & present if not tables or t in tables}

    for table, name in prisma.keys() | runique.keys():
        if table not in common:
            continue
        place = f"{table}.{name}"
        before, after = prisma.get((table, name)), runique.get((table, name))
        if not after:
            found["missing column"].append(place)
        elif not before:
            found["column Prisma doesn't have"].append(place)
        else:
            if before["type"] != after["type"]:
                found[f"type: {before['type']} -> {after['type']}"].append(place)
            if before["required"] != after["required"]:
                change = "required -> nullable" if before["required"] else "nullable -> required"
                found[change].append(place)
            old, new = same_moment(before["default"]), same_moment(after["default"])
            if old != new:
                found[f"default: {old} -> {new}"].append(place)

    for kind, query in (("key", KEYS), ("index", INDEXES), ("enum", ENUMS)):
        prisma, runique = (read(v, query) for v in ("BOT_DATABASE_URL", "DATABASE_URL"))
        for table, name in prisma.keys() | runique.keys():
            if table and table not in common:
                continue
            before, after = prisma.get((table, name)), runique.get((table, name))
            place = f"{table}: {name}" if table else name
            if not after:
                found[f"missing {kind}"].append(place)
            elif not before:
                found[f"{kind} Prisma doesn't have"].append(place)
            elif before["written"] != after["written"]:
                found[f"other {kind}"].append(
                    f"{place}\n      {before['written']}\n      {after['written']}"
                )

    for difference, places in sorted(found.items(), key=lambda item: -len(item[1])):
        print(f"{len(places):5}  {difference}")
        for place in sorted(places)[: None if shows_all else EXAMPLES]:
            print(f"    {place}")
    print(f"{len(common)} tables compared, {sum(map(len, found.values()))} differences")
    return bool(found)


if __name__ == "__main__":
    sys.exit(main())
