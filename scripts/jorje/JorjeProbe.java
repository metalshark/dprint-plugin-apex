// Development-only adapter. Salesforce's JAR supplies the parser, ANTLR and Gson.
import apex.jorje.data.Locations;
import apex.jorje.data.ast.Expr;
import apex.jorje.parser.impl.ApexLexer;
import apex.jorje.parser.impl.ApexParser;
import apex.jorje.parser.impl.CaseInsensitiveReaderStream;
import apex.jorje.parser.impl.apexdoc.ApexDocParser;
import apex.jorje.semantic.compiler.SourceFile;
import apex.jorje.semantic.compiler.parser.ParserEngine;
import apex.jorje.services.exception.ParseException;
import com.google.gson.Gson;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.antlr.runtime.CommonTokenStream;

public class JorjeProbe {
    // For exactly three operands, inspecting the left child determines grouping.
    static String grouping(String text) throws Exception {
        var lexer = new ApexLexer(CaseInsensitiveReaderStream.create(text));
        var tokens = new CommonTokenStream(lexer);
        var parser = new ApexParser(tokens);
        parser.setVersion(SourceFile.builder().setBody(text).build().getVersion());
        Expr root = parser.expression();
        if (tokens.LA(1) != -1 || !lexer.getParseErrors().isEmpty() || !parser.getParseErrors().isEmpty()
                || !lexer.getInternalErrors().isEmpty() || !parser.getInternalErrors().isEmpty())
            return "unparsed";
        Expr left;
        if (root instanceof Expr.BinaryExpr binary) left = binary.left;
        else if (root instanceof Expr.BooleanExpr bool) left = bool.left;
        else if (root instanceof Expr.NullCoalescingExpr coalesce) left = coalesce.left;
        else return "unparsed";
        return left instanceof Expr.VariableExpr ? "right" : "left";
    }

    static String parse(String ext, String text) throws Exception {
        var file = SourceFile.builder().setBody(text).build();
        Object tree;
        List<ParseException> errors;
        if (ext.equals("soql") || ext.equals("sosl")) {
            var lexer = new ApexLexer(CaseInsensitiveReaderStream.create(text));
            lexer.isApexCode(false);
            var parser = new ApexParser(new CommonTokenStream(lexer));
            parser.setVersion(file.getVersion());
            parser.setNewSoqlParserEnabled(true);
            tree = ext.equals("soql") ? parser.soqlQueryEOF() : parser.soslEOF();
            if (!lexer.getInternalErrors().isEmpty() || !parser.getInternalErrors().isEmpty())
                throw new IllegalStateException("Internal query error");
            errors = lexer.getParseErrors().isEmpty() ? parser.getParseErrors() : lexer.getParseErrors();
        } else {
            var mode = ext.equals("apex") ? ParserEngine.Type.ANONYMOUS : ParserEngine.Type.NAMED;
            var output = ParserEngine.get(mode).parse(file,
                ParserEngine.HiddenTokenBehavior.COLLECT_COMMENTS, ParserEngine.SoqlParserType.NEW);
            if (!output.getInternalErrors().isEmpty()) throw new IllegalStateException("Internal Apex error");
            errors = output.getParseErrors();
            tree = output.getUnit();
        }
        if (!errors.isEmpty()) return errors.get(0).getError();
        if (tree == null) throw new IllegalStateException("No parse tree");
        if (Boolean.getBoolean("showTree")) System.err.println(tree);
        return "";
    }

    public static void main(String[] args) throws Exception {
        Locations.useIndexFactory();
        System.err.println("Jorje API " + SourceFile.builder().setBody("").build().getVersion().getExternal());
        var gson = new Gson();
        var input = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        for (String line; (line = input.readLine()) != null;) {
            String[] request = gson.fromJson(line, String[].class);
            String result;
            try {
                result = switch (request[0]) {
                    case "expression" -> grouping(request[1]);
                    case "apexdoc" -> ApexDocParser.parse(request[1], Locations.NONE)
                        .map(d -> d.getDescription() + " | " + d.getParams() + " | "
                            + d.getReturnDescription() + " | " + d.getThrowsDocs() + " | "
                            + d.getExample() + " | " + d.getGroup() + " | " + d.getCustomTags()).orElse("unparsed");
                    default -> parse(request[0], request[1]);
                };
            } catch (Exception | StackOverflowError e) {
                result = "INTERNAL: " + e;
            }
            System.out.println(gson.toJson(result));
        }
    }
}
