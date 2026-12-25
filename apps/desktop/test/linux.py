"""Opens and uses the installed Linux app the way a person would, by the names on its buttons. Run by .github/workflows/apps.yml."""
import glob, os, platform, subprocess, sys, time

os.environ.update(GTK_MODULES="gail:atk-bridge", NO_AT_BRIDGE="0", WEBKIT_DISABLE_COMPOSITING_MODE="1")
subprocess.run(["gsettings", "set", "org.gnome.desktop.interface", "toolkit-accessibility", "true"], check=False)
os.makedirs("pictures", exist_ok=True)
import pyatspi


def picture(name):
    subprocess.run(["import", "-window", "root", f"pictures/{name}.png"], check=False)


def walk(node, depth=0):
    if node is None or depth > 60:
        return
    yield node
    try:
        for i in range(node.childCount):
            yield from walk(node.getChildAtIndex(i), depth + 1)
    except Exception:  # the page changed under us
        return


def find(app, words, seconds=60):
    end, seen = time.time() + seconds, set()
    while time.time() < end:
        if app.poll() is not None:
            picture("gone"); sys.exit(f"The app closed by itself with {app.returncode}")
        for node in walk(pyatspi.Registry.getDesktop(0)):
            try:
                text = node.name or (node.queryText().getText(0, -1) if "Text" in pyatspi.listInterfaces(node) else "")
            except Exception:
                continue
            if words in text:
                return node
            seen.add(text[:60])
        time.sleep(0.5)
    picture("missing"); sys.exit(f"Nothing on the screen says {words!r}. There is: {sorted(seen)[:80]}")


def close(app):
    app.terminate(); app.wait(15)


app = subprocess.Popen(["/usr/bin/isocratic"])
button = find(app, "Try the demo"); time.sleep(3); picture("1-first-page")
button.queryAction().doAction(0)
find(app, "Filter coffee"); find(app, "Caffeine"); time.sleep(3); picture("2-demo")
print("The example opens: the runs and the compounds are on the screen"); close(app)

machine = "arm64" if platform.machine() == "aarch64" else "x86_64"
subprocess.run(["tar", "xzf", glob.glob(f"got/isocratic-cli-linux-{machine}.tar.gz")[0]], check=True)
subprocess.run(["./isocratic", "save", "demo", "Kaffee und Tee, Größe 2.isocratic"], check=True)
app = subprocess.Popen(["/usr/bin/isocratic", os.path.abspath("Kaffee und Tee, Größe 2.isocratic")])
find(app, "Filter coffee"); time.sleep(3); picture("3-project")
if any("Careful with" in (n.name or "") for n in walk(pyatspi.Registry.getDesktop(0))):
    sys.exit("A project nobody changed is called changed")
print("A saved project opens"); close(app)
