import yaml

for path in [".github/workflows/ci.yml", ".github/workflows/release.yml"]:
    d = yaml.safe_load(open(path, encoding="utf-8"))
    print(path, "->", list(d["jobs"]))
    for job, spec in d["jobs"].items():
        for step in spec.get("steps", []):
            if "with" in step and "path" in step["with"]:
                print("   artifact", step["with"].get("name"), "path", step["with"]["path"])
