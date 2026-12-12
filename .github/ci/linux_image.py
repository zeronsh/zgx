#!/usr/bin/env python3
"""ci.yml's Linux image on xeon: its tag, and whether ghcr has it.

`tag` is a hash of every file the image's build reads (INPUTS), so an image
is rebuilt exactly when one of them changes, and a pull request changing
them finds no image of its tag: its Linux jobs run hosted until main builds
it (linux-image.yml). `exists` asks ghcr with the job's token (read).

    linux_image.py tag      the tag, from the checkout
    linux_image.py ref      ghcr.io/zeronsh/zgx-ci-linux:<tag>
"""
import base64
import hashlib
import json
import os
import pathlib
import sys
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
REPOSITORY = "zeronsh/zgx-ci-linux"
INPUTS = (".github/ci/linux-image/Dockerfile", ".github/linux-packages.txt", "scripts/build_vulkan_loader.sh")


def tag(root: pathlib.Path = ROOT) -> str:
    digest = hashlib.sha256()
    for name in INPUTS:
        data = (root / name).read_bytes()
        digest.update(f"{name}\0{len(data)}\0".encode())
        digest.update(data)
    return digest.hexdigest()[:16]


def ref(root: pathlib.Path = ROOT) -> str:
    return f"ghcr.io/{REPOSITORY}:{tag(root)}"


def exists(image_tag: str, token: str, opener=urllib.request.urlopen) -> bool:
    """Whether ghcr has `image_tag`: a registry token for pulling, then the
    manifest's HEAD. 404 is no; any other failure raises (the plan then runs
    the jobs hosted, saying why)."""
    basic = base64.b64encode(f"x-access-token:{token}".encode()).decode()
    request = urllib.request.Request(f"https://ghcr.io/token?scope=repository:{REPOSITORY}:pull",
                                     headers={"Authorization": f"Basic {basic}"})
    with opener(request, timeout=20) as response:
        bearer = json.load(response)["token"]
    request = urllib.request.Request(
        f"https://ghcr.io/v2/{REPOSITORY}/manifests/{image_tag}", method="HEAD",
        headers={"Authorization": f"Bearer {bearer}",
                 "Accept": "application/vnd.oci.image.index.v1+json, application/vnd.oci.image.manifest.v1+json, "
                           "application/vnd.docker.distribution.manifest.v2+json"})
    try:
        with opener(request, timeout=20):
            return True
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return False
        raise


def main() -> int:
    if sys.argv[1:] == ["tag"]:
        print(tag())
    elif sys.argv[1:] == ["ref"]:
        print(ref())
    elif sys.argv[1:] == ["exists"]:
        print("yes" if exists(tag(), os.environ["GITHUB_TOKEN"]) else "no")
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
