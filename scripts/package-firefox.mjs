import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const source = path.join(root, "extension-firefox");
const artifacts = path.join(root, "dist", "firefox");
const arguments_ = process.argv.slice(2);
const sign = arguments_.includes("--sign");
const credentialFlag = arguments_.indexOf("--credentials-file");
const credentialFile = credentialFlag < 0 ? null : arguments_[credentialFlag + 1];
const allowed = new Set(["--sign", "--credentials-file"]);
for (let i = 0; i < arguments_.length; i++) {
  if (!allowed.has(arguments_[i])) throw new Error("Unknown option " + arguments_[i]);
  if (arguments_[i] === "--credentials-file") i++;
}
if (credentialFlag >= 0 && (!credentialFile || credentialFile.startsWith("--"))) {
  throw new Error("--credentials-file needs the path to your private signing .env file.");
}
if (credentialFile && !sign) {
  throw new Error("--credentials-file is only used with --sign.");
}
fs.mkdirSync(artifacts, { recursive: true });

function webExt(command, extra = [], envFile = null) {
  const args = [process.execPath];
  if (envFile) args.push("--env-file=" + path.resolve(envFile));
  args.push("x", "--bun", "web-ext@10.10.0", command,
    "--source-dir", source, ...extra);
  const result = Bun.spawnSync(args, { cwd: root, stdout: "inherit", stderr: "inherit" });
  if (result.exitCode !== 0) {
    throw new Error("Firefox extension " + command + " failed.");
  }
}

webExt("lint");
webExt("build", ["--artifacts-dir", artifacts, "--overwrite-dest"]);
if (sign) {
  if (credentialFile && !fs.statSync(credentialFile).isFile()) {
    throw new Error("The signing credentials path must be a file.");
  }
  if (!credentialFile && (!process.env.WEB_EXT_API_KEY || !process.env.WEB_EXT_API_SECRET)) {
    throw new Error("Mozilla signing needs WEB_EXT_API_KEY and WEB_EXT_API_SECRET. " +
      "Use --credentials-file with a private .env file or set those environment variables.");
  }
  webExt("sign", ["--artifacts-dir", artifacts, "--channel", "unlisted"], credentialFile);
} else {
  console.log("The ZIP is ready for Mozilla signing. It is not yet a permanently installable Firefox add-on.");
}
