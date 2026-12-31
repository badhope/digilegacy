#!/usr/bin/env node
/**
 * Contract fixture gate (R6 · C-21, hardened in R8).
 *
 * `contracts/mocks.json` is hand-written data: nothing type-checks it against
 * `contracts/schemas/*.json`. Earlier versions shipped a small hand-written
 * subset validator; this now uses Ajv (JSON Schema draft 2020-12) plus
 * ajv-formats so the full keyword and `format` semantics are enforced.
 *
 * Run: npm ci (repo root, once) && node tools/contract-check.mjs
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const Ajv2020 = require("ajv/dist/2020").default;
const addFormats = require("ajv-formats").default;

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const SCHEMA_DIR = "contracts/schemas";
const SCHEMA_BASE = "https://contracts.digilegacy.invalid/schemas/";
const failures = [];
let refCount = 0;

function fail(where, message) {
  failures.push(`${where}: ${message}`);
}

function readJson(rel) {
  return JSON.parse(fs.readFileSync(path.join(ROOT, rel), "utf8"));
}

function schemaFiles() {
  return new Set(
    fs
      .readdirSync(path.join(ROOT, SCHEMA_DIR))
      .filter((name) => name.endsWith(".json")),
  );
}

/** Static sanity checks on one schema file: refs exist, required keys are declared, enums/regex compile. */
function checkSchemaFile(file, schema, files) {
  const walk = (node, at) => {
    if (Array.isArray(node)) {
      node.forEach((item, index) => walk(item, `${at}/${index}`));
      return;
    }
    if (node === null || typeof node !== "object") return;
    const here = `${SCHEMA_DIR}/${file}#${at}`;
    if (typeof node.$ref === "string") {
      refCount += 1;
      const [targetFile, pointer] = node.$ref.split("#");
      if (!files.has(targetFile)) fail(here, `$ref target file missing: ${targetFile}`);
      if (pointer) fail(here, `unsupported $ref pointer: ${node.$ref}`);
      if (node.$ref.startsWith("#")) fail(here, `unsupported local $ref: ${node.$ref}`);
    }
    if (node.type !== undefined) {
      const types = Array.isArray(node.type) ? node.type : [node.type];
      for (const type of types) {
        if (!["object", "array", "string", "integer", "number", "boolean", "null"].includes(type)) {
          fail(here, `unknown type "${type}"`);
        }
      }
    }
    if (node.type === "object" || node.properties || node.required) {
      const properties = node.properties && typeof node.properties === "object" ? Object.keys(node.properties) : [];
      if (Array.isArray(node.required)) {
        for (const key of node.required) {
          if (!properties.includes(key) && !(node.additionalProperties && typeof node.additionalProperties === "object")) {
            fail(here, `required "${key}" is not declared in properties`);
          }
        }
      }
    }
    if (typeof node.pattern === "string") {
      try {
        new RegExp(node.pattern);
      } catch {
        fail(here, `invalid pattern: ${node.pattern}`);
      }
    }
    if (typeof node.minLength === "number" && typeof node.maxLength === "number" && node.minLength > node.maxLength) {
      fail(here, `minLength ${node.minLength} > maxLength ${node.maxLength}`);
    }
    if (typeof node.minimum === "number" && typeof node.maximum === "number" && node.minimum > node.maximum) {
      fail(here, `minimum ${node.minimum} > maximum ${node.maximum}`);
    }
    if (typeof node.minItems === "number" && typeof node.maxItems === "number" && node.minItems > node.maxItems) {
      fail(here, `minItems ${node.minItems} > maxItems ${node.maxItems}`);
    }
    if (Array.isArray(node.enum) && node.enum.length === 0) fail(here, "empty enum");
    for (const [key, child] of Object.entries(node)) {
      if (key === "properties" && child && typeof child === "object") {
        for (const [prop, sub] of Object.entries(child)) walk(sub, `${at}/properties/${prop}`);
      } else if (key === "items" || key === "additionalProperties" || key === "prefixItems" || key === "contains" || key === "not") {
        walk(child, `${at}/${key}`);
      } else if (["allOf", "anyOf", "oneOf"].includes(key) && Array.isArray(child)) {
        child.forEach((sub, index) => walk(sub, `${at}/${key}/${index}`));
      } else if (key === "$defs" && child && typeof child === "object") {
        for (const [name, sub] of Object.entries(child)) walk(sub, `${at}/$defs/${name}`);
      }
    }
  };
  walk(schema, "");
}

function main() {
  const files = schemaFiles();
  const commands = readJson("contracts/commands.json").commands;
  const mocks = readJson("contracts/mocks.json");
  const mockData = mocks.data && typeof mocks.data === "object" ? mocks.data : {};

  // 1. Static sanity checks on schema authoring (refs exist, enums/regex compile, ranges sane).
  for (const file of [...files].sort()) {
    const schema = readJson(path.join(SCHEMA_DIR, file));
    checkSchemaFile(file, schema, files);
  }

  // 2. Ajv draft 2020-12: register every schema under an absolute $id so
  //    same-directory relative $refs ("asset.output.json") resolve.
  const ajv = new Ajv2020({ strict: false, allErrors: true, validateFormats: true });
  addFormats(ajv);
  for (const file of [...files].sort()) {
    const schema = readJson(path.join(SCHEMA_DIR, file));
    try {
      ajv.addSchema({ ...schema, $id: SCHEMA_BASE + file });
    } catch (error) {
      fail(`${SCHEMA_DIR}/${file}`, `Ajv addSchema failed: ${error.message}`);
    }
  }
  for (const file of [...files].sort()) {
    try {
      const compiled = ajv.getSchema(SCHEMA_BASE + file);
      if (typeof compiled !== "function") fail(`${SCHEMA_DIR}/${file}`, "Ajv did not compile schema");
    } catch (error) {
      fail(`${SCHEMA_DIR}/${file}`, `Ajv compile failed: ${error.message}`);
    }
  }

  // 3. Command schemas exist, and mock fixtures conform to their output schema.
  const commandNames = new Set();
  let conforming = 0;
  for (const command of commands) {
    commandNames.add(command.name);
    for (const field of ["input", "output"]) {
      const rel = command[field];
      const base = typeof rel === "string" ? path.basename(rel) : "";
      if (!base || !files.has(base)) fail(`contracts/commands.json`, `${command.name}: ${field} schema missing: ${rel}`);
    }
    if (mockData[command.name] === undefined) continue;
    const outputFile = path.basename(command.output || "");
    if (!files.has(outputFile)) continue;
    const validate = ajv.getSchema(SCHEMA_BASE + outputFile);
    if (typeof validate !== "function") {
      fail(`mocks.${command.name}`, `no compiled schema for ${outputFile}`);
      continue;
    }
    if (validate(mockData[command.name])) {
      conforming += 1;
    } else {
      const details = (validate.errors || [])
        .map((error) => `${error.instancePath || "/"} ${error.message}`)
        .join("; ");
      fail(`mocks.${command.name}`, details || "schema validation failed");
    }
  }

  for (const key of Object.keys(mockData)) {
    if (!commandNames.has(key)) fail(`contracts/mocks.json`, `mock for unknown command: ${key}`);
  }

  // 4. Reverse self-test: Ajv must actually reject bad payloads (guards against a
  //    silently disabled/overpermissive validator).
  try {
    const probe = ajv.compile({
      type: "object",
      required: ["a"],
      properties: { a: { type: "string", minLength: 2 } },
      additionalProperties: false,
    });
    const invalid = [{ a: "x" }, { a: 1 }, { a: "ok", extra: true }];
    const rejected = invalid.filter((value) => !probe(value)).length;
    if (rejected !== invalid.length) fail("contract-check", `reverse self-test: ${rejected}/${invalid.length} rejected`);
  } catch (error) {
    fail("contract-check", `reverse self-test failed to compile: ${error.message}`);
  }

  const covered = commands.filter((command) => mockData[command.name] !== undefined).length;
  if (failures.length) {
    console.error(`contract-check: FAILED (${failures.length})`);
    for (const failure of failures) console.error(`- ${failure}`);
    process.exit(1);
  }
  console.log("contract-check: OK");
  console.log(`- schemas validated: ${files.size} (${refCount} $ref resolved)`);
  console.log(`- mock fixtures: ${covered}/${commands.length} commands covered, ${conforming}/${covered} conform to output schemas`);
}

main();
