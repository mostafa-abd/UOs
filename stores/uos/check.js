/**
 * Checks the catalogue of the uos Store against schema.json, which knows only the few words that
 * are used there. What comes from the network goes through this too, before it is shown.
 */
const kinds = {
  object: (value) => value !== null && typeof value === 'object' && !Array.isArray(value),
  array: Array.isArray,
  string: (value) => typeof value === 'string',
  integer: Number.isInteger,
  boolean: (value) => typeof value === 'boolean',
};

/** Every problem as "place: what is wrong". An empty list means that all is well. */
export function problemsIn(value, schema, root = schema, place = 'it') {
  if (schema.$ref) {
    const target = schema.$ref
      .split('/')
      .slice(1)
      .reduce((part, key) => part[key], root);
    return problemsIn(value, target, root, place);
  }
  if ('const' in schema && value !== schema.const) return [`${place}: has to be ${schema.const}`];
  if (schema.enum && !schema.enum.includes(value))
    return [`${place}: has to be one of ${schema.enum.join(', ')}`];
  if (schema.oneOf) {
    const answers = schema.oneOf.map((one) => problemsIn(value, one, root, place));
    if (answers.some((problems) => !problems.length)) return [];
    // The kind that was meant explains best what is wrong.
    const meant = schema.oneOf.findIndex((one) => one.properties?.type?.const === value?.type);
    return meant < 0 ? [`${place}: is none of the known kinds`] : answers[meant];
  }
  if (schema.type && !kinds[schema.type](value))
    return [`${place}: has to be of type ${schema.type}`];

  const problems = [];
  if (typeof value === 'string') {
    if (value.length < (schema.minLength ?? 0)) problems.push(`${place}: is too short`);
    if (value.length > (schema.maxLength ?? Infinity)) problems.push(`${place}: is too long`);
    if (schema.pattern && !new RegExp(schema.pattern, 'u').test(value))
      problems.push(`${place}: is not written as it has to be`);
    // Nothing here is markup, and nothing may confuse the screen.
    if (/[<>\p{Cc}\p{Cf}]/u.test(value)) problems.push(`${place}: has signs that are not allowed`);
  }
  if (typeof value === 'number') {
    if (value < (schema.minimum ?? -Infinity)) problems.push(`${place}: is too small`);
    if (value > (schema.maximum ?? Infinity)) problems.push(`${place}: is too big`);
  }
  if (Array.isArray(value)) {
    if (value.length < (schema.minItems ?? 0)) problems.push(`${place}: has too few parts`);
    if (value.length > (schema.maxItems ?? Infinity)) problems.push(`${place}: has too many parts`);
    if (schema.items)
      value.forEach((part, i) =>
        problems.push(...problemsIn(part, schema.items, root, `${place} › ${part?.id ?? i + 1}`)),
      );
  } else if (kinds.object(value)) {
    for (const key of schema.required ?? [])
      if (!Object.hasOwn(value, key)) problems.push(`${place}: ${key} is missing`);
    for (const [key, part] of Object.entries(value)) {
      const known = Object.hasOwn(schema.properties ?? {}, key) && schema.properties[key];
      if (known) problems.push(...problemsIn(part, known, root, `${place} › ${key}`));
      else if (schema.additionalProperties === false) problems.push(`${place}: ${key} is unknown`);
    }
  }
  return problems;
}

export const problemsInApp = (app, schema) =>
  problemsIn(app, schema.$defs.app, schema, app?.id ?? 'app');
