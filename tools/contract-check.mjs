#!/usr/bin/env node
/**
 * Contract fixture gate (R6 · C-21).
 *
 * The generator makes names, enums and references line up across consumers, but
 * `contracts/mocks.json` is hand-written data: nothing type-checks it. In the
 * Rust-first generators we studied (typeshare / specta / utoipa), the compiler plays
 * that role; in a schema-first repo the equivalent is validating every mock fixture
 * against the command's output schema and validating the schemas themselves.
 *
 * Zero dependencies: implements only the JSON Schema keywords our contracts use:
 *   type, required, properties, additionalProperties (bool | schema), items,
 *   minItems, maxItems, enum, const, minLength, maxLength, pattern, minimum,
 *   maximum, $ref (same-directory file refs, e.g. "asset.output.json").
 * Ignored (documentation / annotation only): $schema, title, description, default, format.
 *
 * Run: node tools/contract-check.mjs
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const SCHEMA_DIR = "contracts/schemas";
const failures = [];
let refCount = 0;

function fail(where, message) {
  failures.push(`${where}: ${message}`);
}

function readJson(rel) {
  return JSON.parse(fs.readFileSync(path.join(ROOT, rel), "utf8"));
}

function sameValue(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}

function typeMatches(type, value) {
  switch (type) {
    case "object":
      return value !== null && typeof value === "object" && !Array.isArray(value);
    case "array":
      return Array.isArray(value);
    case "string":
      return typeof value === "string";
    case "integer":
      return typeof value === "number" && Number.isInteger(value);
    case "number":
      return typeof value === "number" && Number.isFinite(value);
    case "boolean":
      return typeof value === "boolean";
    case "null":
      return value === null;
    default:
      return false;
  }
}

function strLength(value) {
  return [...value].length;
}

function schemaFiles() {
  return new Set(
    fs
      .readdirSync(path.join(ROOT, SCHEMA_DIR))
      .filter((name) => name.endsWith(".json")),
  );
}

/**
 * @param {object} schema
 * @param {unknown} value
 * @param {string} where  human path (command name + json pointer-ish)
 * @param {string} file   schema file the node came from (for $ref resolution)
 * @param {Set<string>} files
 * @param {string} at     JSON pointer inside the schema, for error messages
 */
function validate(schema, value, where, file, files, at) {
  if (schema === true || schema === null || typeof schema !== "object") return;
  const here = `${where} @ ${file}#${at}`;

  if (typeof schema.$ref === "string") {
    refCount += 1;
    const ref = schema.$ref;
    if (ref.startsWith("#")) {
      fail(`${where} @ ${file}#${at}`, `unsupported local $ref: ${ref}`);
    } else {
      const [targetFile, pointer] = ref.split("#");
      if (pointer) fail(`${here}`, `unsupported $ref pointer: ${ref}`);
      else if (!files.has(targetFile)) fail(`${here}`, `$ref target file missing: ${targetFile}`);
      else {
        const target = readJson(path.join(SCHEMA_DIR, targetFile));
        validate(target, value, where, targetFile, files, "");
      }
    }
  }

  if (schema.type !== undefined) {
    const types = Array.isArray(schema.type) ? schema.type : [schema.type];
    if (!types.some((type) => typeMatches(type, value))) {
      fail(here, `expected ${types.join("|")}, got ${value === null ? "null" : Array.isArray(value) ? "array" : typeof value}`);
      return;
    }
  }

  if (schema.const !== undefined && !sameValue(schema.const, value)) {
    fail(here, `expected const ${JSON.stringify(schema.const)}, got ${JSON.stringify(value)}`);
  }
  if (Array.isArray(schema.enum) && !schema.enum.some((item) => sameValue(item, value))) {
    fail(here, `value ${JSON.stringify(value)} not in enum [${schema.enum.map((item) => JSON.stringify(item)).join(", ")}]`);
  }

  if (typeof value === "string") {
    if (typeof schema.minLength === "number" && strLength(value) < schema.minLength) {
      fail(here, `string shorter than minLength ${schema.minLength}`);
    }
    if (typeof schema.maxLength === "number" && strLength(value) > schema.maxLength) {
      fail(here, `string longer than maxLength ${schema.maxLength}`);
    }
    if (typeof schema.pattern === "string") {
      let pattern = null;
      try {
        pattern = new RegExp(schema.pattern);
      } catch {
        fail(`${file}#${at}`, `invalid pattern: ${schema.pattern}`);
      }
      if (pattern && !pattern.test(value)) fail(here, `string does not match pattern ${schema.pattern}`);
    }
  }

  if (typeof value === "number") {
    if (typeof schema.minimum === "number" && value < schema.minimum) {
      fail(here, `${value} < minimum ${schema.minimum}`);
    }
    if (typeof schema.maximum === "number" && value > schema.maximum) {
      fail(here, `${value} > maximum ${schema.maximum}`);
    }
  }

  if (Array.isArray(value)) {
    if (typeof schema.minItems === "number" && value.length < schema.minItems) {
      fail(here, `array has ${value.length} items, minItems ${schema.minItems}`);
    }
    if (typeof schema.maxItems === "number" && value.length > schema.maxItems) {
      fail(here, `array has ${value.length} items, maxItems ${schema.maxItems}`);
    }
    if (schema.items && typeof schema.items === "object") {
      value.forEach((item, index) => validate(schema.items, item, `${where}[${index}]`, file, files, `${at}/items`));
    }
  }

  if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    const properties = schema.properties && typeof schema.properties === "object" ? schema.properties : {};
    if (Array.isArray(schema.required)) {
      for (const key of schema.required) {
        if (!Object.prototype.hasOwnProperty.call(value, key)) {
          fail(here, `missing required property "${key}"`);
        }
      }
    }
    for (const [key, item] of Object.entries(value)) {
      if (Object.prototype.hasOwnProperty.call(properties, key)) {
        validate(properties[key], item, `${where}.${key}`, file, files, `${at}/properties/${key}`);
      } else if (schema.additionalProperties === false) {
        fail(here, `unexpected property "${key}" (additionalProperties: false)`);
      } else if (schema.additionalProperties && typeof schema.additionalProperties === "object") {
        validate(schema.additionalProperties, item, `${where}.${key}`, file, files, `${at}/additionalProperties`);
      }
    }
  }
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

  for (const file of [...files].sort()) {
    const schema = readJson(path.join(SCHEMA_DIR, file));
    checkSchemaFile(file, schema, files);
  }

  const commandNames = new Set();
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
    const output = readJson(path.join(SCHEMA_DIR, outputFile));
    validate(output, mockData[command.name], `mocks.${command.name}`, outputFile, files, "");
  }

  for (const key of Object.keys(mockData)) {
    if (!commandNames.has(key)) fail(`contracts/mocks.json`, `mock for unknown command: ${key}`);
  }

  const covered = commands.filter((command) => mockData[command.name] !== undefined).length;
  if (failures.length) {
    console.error(`contract-check: FAILED (${failures.length})`);
    for (const failure of failures) console.error(`- ${failure}`);
    process.exit(1);
  }
  console.log("contract-check: OK");
  console.log(`- schemas validated: ${files.size} (${refCount} $ref resolved)`);
  console.log(`- mock fixtures: ${covered}/${commands.length} commands covered, ${covered}/${covered} conform to output schemas`);
}

main();
