"use strict";

function createCaseInsensitiveRegex(word) {
  return new RegExp(
    word
      .split("")
      .map((letter) => `[${letter.toLowerCase()}${letter.toUpperCase()}]`)
      .join(""),
  );
}

function ci(keyword) {
  const words = keyword.split(" ");
  return words.length === 1
    ? alias(token(createCaseInsensitiveRegex(keyword)), keyword)
    : seq(...words.map(ci));
}

function commaJoined(expression) {
  return optional(commaJoined1(expression));
}

function commaJoined1(expression) {
  return joined(",", expression);
}

function joined(joinedBy, expression) {
  return seq(expression, repeat(seq(joinedBy, expression)));
}

module.exports = { ci, commaJoined, commaJoined1, joined };
